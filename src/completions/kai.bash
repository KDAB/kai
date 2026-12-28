# SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
#
# SPDX-License-Identifier: MIT
#
# kai completions for bash
# Add to ~/.bashrc: eval "$(kai completions bash)"

_kai()
{
    local cur prev words cword
    if declare -F _init_completion >/dev/null; then
        _init_completion || return
    else
        cur="${COMP_WORDS[COMP_CWORD]}"
        prev="${COMP_WORDS[COMP_CWORD-1]}"
        words=("${COMP_WORDS[@]}")
        cword=$COMP_CWORD
    fi

    local commands="convert update remove list source settings change-repositories-folder tools install catalog help"
    local source_commands="add remove list enable update help"
    local tools="claude gemini copilot opencode codex vibe"

    # Find the subcommand (and the source subcommand) already typed.
    local cmd="" subcmd="" i
    for ((i = 1; i < cword; i++)); do
        case "${words[i]}" in
            -*) ;;
            *)
                if [[ -z $cmd ]]; then
                    cmd="${words[i]}"
                elif [[ $cmd == source && -z $subcmd ]]; then
                    subcmd="${words[i]}"
                    break
                fi
                ;;
        esac
    done

    case "$prev" in
        --from | --to | --tool)
            COMPREPLY=($(compgen -W "$tools" -- "$cur"))
            return
            ;;
        --agent)
            # update --agent takes a tool, install --agent an agent name.
            if [[ $cmd == update ]]; then
                COMPREPLY=($(compgen -W "$tools" -- "$cur"))
            fi
            return
            ;;
        --skill | --command | --instruction)
            return
            ;;
    esac

    case "$cmd" in
        "")
            if [[ $cur == -* ]]; then
                COMPREPLY=($(compgen -W "-g --global -h --help -V --version" -- "$cur"))
            else
                # Either a subcommand or the project path.
                COMPREPLY=($(compgen -W "$commands" -- "$cur"))
                if declare -F _filedir >/dev/null; then
                    _filedir -d
                else
                    COMPREPLY+=($(compgen -d -- "$cur"))
                fi
            fi
            ;;
        convert)
            COMPREPLY=($(compgen -W "--from --to -h --help" -- "$cur"))
            ;;
        update)
            COMPREPLY=($(compgen -W "--agent -y --yes -h --help" -- "$cur"))
            ;;
        install)
            COMPREPLY=($(compgen -W "--agent --skill --command --instruction --tool --all -h --help" -- "$cur"))
            ;;
        source)
            case "$subcmd" in
                "")
                    if [[ $cur == -* ]]; then
                        COMPREPLY=($(compgen -W "-h --help" -- "$cur"))
                    else
                        COMPREPLY=($(compgen -W "$source_commands" -- "$cur"))
                    fi
                    ;;
                add)
                    # kai source add <path or URL> [name]
                    if [[ $cur == -* ]]; then
                        COMPREPLY=($(compgen -W "-h --help" -- "$cur"))
                    elif declare -F _filedir >/dev/null; then
                        _filedir -d
                    else
                        COMPREPLY=($(compgen -d -- "$cur"))
                    fi
                    ;;
                help)
                    COMPREPLY=($(compgen -W "$source_commands" -- "$cur"))
                    ;;
                *)
                    COMPREPLY=($(compgen -W "-h --help" -- "$cur"))
                    ;;
            esac
            ;;
        help)
            COMPREPLY=($(compgen -W "$commands" -- "$cur"))
            ;;
        *)
            COMPREPLY=($(compgen -W "-h --help" -- "$cur"))
            ;;
    esac
}

complete -F _kai kai
