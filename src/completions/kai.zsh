# SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
#
# SPDX-License-Identifier: MIT
#
# kai completions for zsh
# Add to ~/.zshrc, after compinit: eval "$(kai completions zsh)"

_kai_tools() {
    local -a tools
    tools=(
        'claude:Claude CLI'
        'gemini:Gemini CLI'
        'copilot:GitHub Copilot'
        'opencode:OpenCode (Claude Code-compatible)'
        'codex:OpenAI Codex'
        'vibe:Mistral Vibe CLI'
    )
    _describe -t tools 'tool' tools
}

_kai_commands() {
    local -a commands
    commands=(
        'convert:Convert the installed agents/skills/commands for use with another tool'
        'update:Update installed agents/skills/commands to the latest version'
        'remove:Remove the installed agents/skills/commands from your project'
        'list:List all deployments that are installed in the project directory'
        'source:Manage source repositories'
        'settings:Display the current settings'
        'change-repositories-folder:Change the folder for repositories'
        'tools:List all tools'
        'install:Install tools'
        'catalog:Use catalog'
        'help:Print help for the given subcommand'
    )
    _describe -t commands 'kai command' commands
}

_kai_source_commands() {
    local -a commands
    commands=(
        'add:Add source repository'
        'remove:Remove source repositories'
        'list:List source repositories'
        'enable:Enable source repositories'
        'update:Update source repositories'
        'help:Print help for the given subcommand'
    )
    _describe -t commands 'kai source command' commands
}

_kai_source() {
    local curcontext="$curcontext" state line
    _arguments -C \
        '(- *)'{-h,--help}'[Print help]' \
        '1: :_kai_source_commands' \
        '*:: :->args'

    case $state in
        args)
            case $words[1] in
                add)
                    _arguments \
                        '(- *)'{-h,--help}'[Print help]' \
                        '1:path or URL of the source repository:_files -/' \
                        '2:name of repository:'
                    ;;
                help)
                    _arguments '1: :_kai_source_commands'
                    ;;
                *)
                    _arguments '(- *)'{-h,--help}'[Print help]'
                    ;;
            esac
            ;;
    esac
}

_kai() {
    local curcontext="$curcontext" state line
    _arguments -C \
        '(path)'{-g,--global}'[Use global path ($HOME/) instead of a project path]' \
        '(- *)'{-h,--help}'[Print help]' \
        '(- *)'{-V,--version}'[Print version]' \
        '1: :->command_or_path' \
        '*:: :->args'

    case $state in
        command_or_path)
            _alternative \
                'commands: :_kai_commands' \
                'path:path to your project:_files -/'
            ;;
        args)
            case $words[1] in
                convert)
                    _arguments \
                        '(- *)'{-h,--help}'[Print help]' \
                        '--from=[Deployment to convert from]: :_kai_tools' \
                        '--to=[Deployment to convert to]: :_kai_tools'
                    ;;
                update)
                    _arguments \
                        '(- *)'{-h,--help}'[Print help]' \
                        '--agent=[Specify the agent to update]: :_kai_tools' \
                        '(-y --yes)'{-y,--yes}'[Automatically confirm the update]'
                    ;;
                install)
                    _arguments \
                        '(- *)'{-h,--help}'[Print help]' \
                        '*--agent=[Specify agent(s) to install]:agent name:' \
                        '*--skill=[Specify skill(s) to install]:skill name:' \
                        '*--command=[Specify command(s) to install]:command name:' \
                        '*--instruction=[Specify instruction(s) to install]:instruction name:' \
                        '*--tool=[Specify target tool(s) to deploy to]: :_kai_tools' \
                        '--all[Install all available elements]'
                    ;;
                source)
                    _kai_source
                    ;;
                help)
                    _arguments '1: :_kai_commands'
                    ;;
                *)
                    _arguments '(- *)'{-h,--help}'[Print help]'
                    ;;
            esac
            ;;
    esac
}

(( $+functions[compdef] )) && compdef _kai kai
