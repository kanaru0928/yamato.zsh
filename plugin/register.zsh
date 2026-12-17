zle -N _yamato_receive
zle -N _yamato_installed
add-zsh-hook preexec _yamato_preexec
add-zsh-hook precmd _yamato_precmd
add-zsh-hook precmd _yamato_finish_precmd
add-zle-hook-widget line-init _yamato_line_init
add-zle-hook-widget line-init _yamato_start
add-zle-hook-widget line-pre-redraw _yamato_resize
