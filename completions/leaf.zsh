#compdef leaf

_leaf() {
    local -a flags

    flags=(
        '-h[Show help message and exit]'
        '--help[Show help message and exit]'
        '-V[Show version information and exit]'
        '--version[Show version information and exit]'
        '-w[Watch file for changes and reload]'
        '--watch[Watch file for changes and reload]'
        '--theme[Set color theme preset]:theme:(ansi arctic forest ocean-dark solarized-dark)'
        '-e[Set external editor]:editor:(nano vim vi nvim micro hx emacs jed code codium subl gedit kate mousepad zed xjed notepad notepad++)'
        '--editor[Set external editor]:editor:(nano vim vi nvim micro hx emacs jed code codium subl gedit kate mousepad zed xjed notepad notepad++)'
        '--inline[Render to stdout (no TUI)]:format:(ansi plain)'
        '-d[View git diff (positional path restricts scope)]::spec:(working cached staged)'
        '--diff[View git diff (positional path restricts scope)]::spec:(working cached staged)'
        '--width[Set maximum content width (min: 20)]:width:'
        '--picker[Open the file browser picker]'
        '--fuzzy[Open the fuzzy file picker (KEYWORD pre-fills the filter)]::keyword:'
        '-H[Open picker, or edit/remove/list file history]::action:(edit remove list)'
        '--history[Open picker, or edit/remove/list file history]::action:(edit remove list)'
        '-l[Open the most recent from file history]'
        '--last[Open the most recent from file history]'
        '--config[Open, reset or remove configuration file]::action:(reset remove)'
        '--update[Update leaf to the latest version]'
        '--no-mouse[Start with mouse capture off (toggle with Shift+M)]'
        '--auto-complete[Install, dump or remove shell completions]::shell:(bash zsh fish powershell nushell dump remove)'
    )

    _arguments -s $flags '*:file:_files'
}

if [ "$funcstack[1]" = "_leaf" ]; then
    _leaf "$@"
else
    compdef _leaf leaf
fi
