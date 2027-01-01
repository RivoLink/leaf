_leaf() {
    local cur prev
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"

    case "$prev" in
        --theme)
            COMPREPLY=($(compgen -W "ansi arctic forest ocean-dark solarized-dark" -- "$cur"))
            return
            ;;
        --editor|-e)
            COMPREPLY=($(compgen -W "nano vim vi nvim micro hx emacs jed code codium subl gedit kate mousepad zed xjed notepad notepad++" -- "$cur"))
            return
            ;;
        --inline)
            COMPREPLY=($(compgen -W "ansi plain" -- "$cur"))
            return
            ;;
        --diff|-d)
            COMPREPLY=($(compgen -W "working cached staged" -- "$cur"))
            return
            ;;
        --config)
            COMPREPLY=($(compgen -W "reset remove" -- "$cur"))
            return
            ;;
        --history|-H)
            COMPREPLY=($(compgen -W "edit remove list" -- "$cur"))
            return
            ;;
        --auto-complete)
            COMPREPLY=($(compgen -W "bash zsh fish powershell nushell dump remove" -- "$cur"))
            return
            ;;
    esac

    if [[ "$cur" == -* ]]; then
        COMPREPLY=($(compgen -W "--help --version --watch --theme --editor --inline --diff --width --picker --fuzzy --history --last --config --update --no-mouse --auto-complete -h -V -w -e -d -H -l" -- "$cur"))
        return
    fi

    COMPREPLY=($(compgen -f -- "$cur"))
}

complete -o filenames -F _leaf leaf
