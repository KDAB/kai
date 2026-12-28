# SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
#
# SPDX-License-Identifier: MIT
#
# kai completions for PowerShell
# Add to $PROFILE: Invoke-Expression (&kai completions powershell | Out-String)

Register-ArgumentCompleter -Native -CommandName kai, kai.exe -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    $commands = [ordered]@{
        'convert'                    = 'Convert the installed agents/skills/commands for use with another tool'
        'update'                     = 'Update installed agents/skills/commands to the latest version'
        'remove'                     = 'Remove the installed agents/skills/commands from your project'
        'list'                       = 'List all deployments that are installed in the project directory'
        'source'                     = 'Manage source repositories'
        'settings'                   = 'Display the current settings'
        'change-repositories-folder' = 'Change the folder for repositories'
        'tools'                      = 'List all tools'
        'install'                    = 'Install tools'
        'catalog'                    = 'Use catalog'
        'help'                       = 'Print help for the given subcommand'
    }
    $sourceCommands = [ordered]@{
        'add'    = 'Add source repository'
        'remove' = 'Remove source repositories'
        'list'   = 'List source repositories'
        'enable' = 'Enable source repositories'
        'update' = 'Update source repositories'
        'help'   = 'Print help for the given subcommand'
    }
    $tools = [ordered]@{
        'claude'   = 'Claude CLI'
        'gemini'   = 'Gemini CLI'
        'copilot'  = 'GitHub Copilot'
        'opencode' = 'OpenCode (Claude Code-compatible)'
        'codex'    = 'OpenAI Codex'
        'vibe'     = 'Mistral Vibe CLI'
    }
    $helpOptions = [ordered]@{ '-h' = 'Print help'; '--help' = 'Print help' }

    # Words typed before the one being completed (without the command name).
    $words = @($commandAst.CommandElements | Select-Object -Skip 1 |
        Where-Object { $_.Extent.EndOffset -lt $cursorPosition } |
        ForEach-Object { $_.Extent.Text })

    $cmd = $null
    $subcmd = $null
    foreach ($w in $words) {
        if ($w.StartsWith('-')) { continue }
        if (-not $cmd) { $cmd = $w }
        elseif ($cmd -eq 'source' -and -not $subcmd) { $subcmd = $w; break }
    }
    $prev = if ($words.Count -gt 0) { $words[-1] } else { '' }

    function New-Completions($table) {
        foreach ($key in $table.Keys) {
            if ($key -like "$wordToComplete*") {
                [System.Management.Automation.CompletionResult]::new($key, $key, 'ParameterValue', $table[$key])
            }
        }
    }

    function New-DirectoryCompletions {
        Get-ChildItem -Directory -Path "$wordToComplete*" -ErrorAction SilentlyContinue | ForEach-Object {
            $path = Resolve-Path -Relative $_.FullName
            [System.Management.Automation.CompletionResult]::new($path, $_.Name, 'ProviderContainer', $_.FullName)
        }
    }

    # update --agent takes a tool, install --agent an agent name.
    if ($prev -in '--from', '--to', '--tool' -or ($prev -eq '--agent' -and $cmd -eq 'update')) {
        return New-Completions $tools
    }
    if ($prev -in '--agent', '--skill', '--command', '--instruction') {
        return
    }

    switch ($cmd) {
        $null {
            if ($wordToComplete.StartsWith('-')) {
                New-Completions ([ordered]@{
                        '-g' = 'Use global path ($HOME/) instead of a project path'
                        '--global' = 'Use global path ($HOME/) instead of a project path'
                        '-h' = 'Print help'; '--help' = 'Print help'
                        '-V' = 'Print version'; '--version' = 'Print version'
                    })
            } else {
                New-Completions $commands
                New-DirectoryCompletions
            }
        }
        'convert' {
            New-Completions ([ordered]@{
                    '--from' = 'Deployment to convert from'
                    '--to' = 'Deployment to convert to'
                    '-h' = 'Print help'; '--help' = 'Print help'
                })
        }
        'update' {
            New-Completions ([ordered]@{
                    '--agent' = 'Specify the agent to update'
                    '-y' = 'Automatically confirm the update'
                    '--yes' = 'Automatically confirm the update'
                    '-h' = 'Print help'; '--help' = 'Print help'
                })
        }
        'install' {
            New-Completions ([ordered]@{
                    '--agent' = 'Specify agent(s) to install'
                    '--skill' = 'Specify skill(s) to install'
                    '--command' = 'Specify command(s) to install'
                    '--instruction' = 'Specify instruction(s) to install'
                    '--tool' = 'Specify target tool(s) to deploy to'
                    '--all' = 'Install all available elements'
                    '-h' = 'Print help'; '--help' = 'Print help'
                })
        }
        'source' {
            switch ($subcmd) {
                $null {
                    if ($wordToComplete.StartsWith('-')) { New-Completions $helpOptions }
                    else { New-Completions $sourceCommands }
                }
                'add' {
                    if ($wordToComplete.StartsWith('-')) { New-Completions $helpOptions }
                    else { New-DirectoryCompletions }
                }
                'help' { New-Completions $sourceCommands }
                default { New-Completions $helpOptions }
            }
        }
        'help' { New-Completions $commands }
        default { New-Completions $helpOptions }
    }
}
