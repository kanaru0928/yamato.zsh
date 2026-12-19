mod protocol;

use std::{env, io, path::PathBuf, thread, time::Duration};
use yamato_core::{Cache, Generation, config, directory, kubernetes, tools};

fn main() -> io::Result<()> {
    // The plugin passes where it sources the configuration script from. The
    // script is refreshed in the background, and the plugin applies a new one
    // from its next prompt.
    if let (Some(output), Some(home)) = (env::args_os().nth(1), env::var_os("HOME")) {
        let home = PathBuf::from(home);
        let dir = config::directory(&home, env::var_os("XDG_CONFIG_HOME").as_deref());
        thread::spawn(move || {
            if config::sync(&home, &dir, &PathBuf::from(output)).unwrap_or(false) {
                let _ = protocol::send("config");
            }
        });
    }
    protocol::start()?;
    let mut directory = Cache::new(Duration::from_secs(5));
    let mut tools: Cache<Vec<tools::Version>> = Cache::new(Duration::from_secs(30));
    let mut kubernetes = Cache::new(Duration::from_secs(5));
    let mut input = io::stdin().lock();

    while let Some(request) = protocol::receive(&mut input)? {
        let context = &request.context;
        let key = request.generation;
        let directory_key = Generation {
            context: directory::key(context, &request.sources),
            command: key.command,
        };
        // Each source delivers its own value immediately. Only the next
        // request depends on all sources having finished.
        thread::scope(|scope| -> io::Result<()> {
            let kube = request.sources.kubernetes.then(|| {
                scope.spawn(|| {
                    let (value, ttl) = kubernetes.resolve(key, |previous| {
                        kubernetes::fetch(context).unwrap_or_else(|_| previous.cloned().flatten())
                    });
                    protocol::reply(
                        request.id,
                        "kubernetes",
                        protocol::kubernetes_fields(value.as_ref()),
                        ttl,
                    )
                })
            });
            let worker = scope.spawn(|| {
                let (versions, ttl) = tools.resolve(key, |previous| {
                    tools::fetch(
                        context,
                        &request.sources.tools,
                        previous.map_or(&[], Vec::as_slice),
                    )
                });
                protocol::reply(request.id, "tools", protocol::tool_fields(versions), ttl)
            });
            let (value, ttl) = directory.resolve(directory_key, |previous| {
                directory::fetch(context, &request.sources, previous)
            });
            protocol::reply(
                request.id,
                "directory",
                protocol::directory_fields(value),
                ttl,
            )?;
            if let Some(kube) = kube {
                kube.join().unwrap()?;
            }
            worker.join().unwrap()
        })?;
        protocol::send(&format!("{} done", request.id))?;
    }
    Ok(())
}
