mod protocol;

use std::{io, thread, time::Duration};
use yamato_core::{Cache, directory, tools};

fn main() -> io::Result<()> {
    protocol::start()?;
    let mut directory = Cache::new(Duration::from_secs(5));
    let mut tools: Cache<Vec<tools::Version>> = Cache::new(Duration::from_secs(30));
    let mut input = io::stdin().lock();

    while let Some(request) = protocol::receive(&mut input)? {
        let context = &request.context;
        let key = request.generation;
        // Each source delivers its own value immediately. Only the next
        // request depends on both sources having finished.
        thread::scope(|scope| -> io::Result<()> {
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
            let (value, ttl) = directory.resolve(key, |previous| {
                directory::fetch(context, &request.sources, previous)
            });
            protocol::reply(
                request.id,
                "directory",
                protocol::directory_fields(value),
                ttl,
            )?;
            worker.join().unwrap()
        })?;
        protocol::send(&format!("{} done", request.id))?;
    }
    Ok(())
}
