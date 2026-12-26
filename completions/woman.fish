# Fish completions for woman — AI-translated man pages
#
# Install: copy to ~/.config/fish/completions/woman.fish
# or run:  cp completions/woman.fish ~/.config/fish/completions/

# Replace any definitions already loaded in the current shell.
complete -e -c woman

function __woman_in_model_mode
    set -l tokens (commandline -opc)
    for token in $tokens
        if test "$token" = model -o "$token" = --model
            return 0
        end
    end
    return 1
end

function __woman_model_subcommand
    set -l tokens (commandline -opc)
    set -l model_index 0
    for i in (seq (count $tokens))
        if test "$tokens[$i]" = model -o "$tokens[$i]" = --model
            set model_index $i
            break
        end
    end

    if test $model_index -eq 0
        return 1
    end

    set -l subcommand_index (math $model_index + 1)
    if test (count $tokens) -lt $subcommand_index
        return 1
    end

    switch $tokens[$subcommand_index]
        case list show set-provider set-model set-key clear-key set-url set-thinking set-effort set-context
            echo $tokens[$subcommand_index]
            return 0
    end
    return 1
end

function __woman_no_model_subcommand
    set -l subcommand (__woman_model_subcommand)
    test -z "$subcommand"
end

function __woman_model_subcommand_is
    set -l subcommand (__woman_model_subcommand)
    test "$subcommand" = "$argv[1]"
end

function __woman_model_no_args
    set -l args (__woman_model_subcommand_args)
    test (count $args) -eq 0
end

function __woman_cached_models
    set -l cache_home
    if set -q XDG_CACHE_HOME; and string match -q '/*' -- "$XDG_CACHE_HOME"
        set cache_home $XDG_CACHE_HOME
    else if set -q HOME; and test -n "$HOME"
        set cache_home $HOME/.cache
    else
        return
    end

    set -l cache_file $cache_home/woman/models.txt
    if test -r $cache_file
        cat $cache_file
    end
end

function __woman_model_subcommand_args
    set -l tokens (commandline -opc)
    set -l model_index 0
    for i in (seq (count $tokens))
        if test "$tokens[$i]" = model -o "$tokens[$i]" = --model
            set model_index $i
            break
        end
    end

    if test $model_index -eq 0
        return 1
    end

    set -l subcommand_index (math $model_index + 1)
    if test (count $tokens) -le $subcommand_index
        return 1
    end

    for i in (seq (math $subcommand_index + 1) (count $tokens))
        echo $tokens[$i]
    end
end

complete -xc woman -a "(__fish_complete_man)"

complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 1  -d 'Program section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 1p -d 'POSIX program section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 2  -d 'Syscall section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 3  -d 'Library section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 3p -d 'POSIX library section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 4  -d 'Device section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 5  -d 'File format section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 6  -d 'Games section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 7  -d 'Misc section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 8  -d 'Admin section'
complete -xc woman -n 'not __woman_in_model_mode; and not __fish_complete_man' -a 9  -d 'Kernel section'

complete -c woman -n 'not __woman_in_model_mode' -s w -l path -l where -d 'Print translated page path instead of displaying'
complete -c woman -n 'not __woman_in_model_mode' -l retranslate -d 'Retranslate and overwrite cached pages'

complete -c woman -n 'not __woman_in_model_mode' -a model  -d 'Manage API model configuration'
complete -c woman -n 'not __woman_in_model_mode' -l model -d 'Manage API model configuration'

complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a list         -d 'List available models'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a show         -d 'Show current configuration'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-provider -d 'Set the API provider'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-model    -d 'Set the active model name'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-key      -d 'Set the API key'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a clear-key    -d 'Remove the stored API key'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-url      -d 'Set the API base URL'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-thinking -d 'Set DeepSeek thinking mode'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-effort   -d 'Set DeepSeek reasoning effort'
complete -c woman -n '__woman_in_model_mode; and __woman_no_model_subcommand' -a set-context  -d 'Set Ollama context length'

complete -c woman -n '__woman_in_model_mode; and __woman_model_subcommand_is set-provider; and __woman_model_no_args' -a 'openai deepseek ollama opencode-go opencode' -d 'API provider'
complete -c woman -n '__woman_in_model_mode; and __woman_model_subcommand_is set-thinking; and __woman_model_no_args' -a 'enabled disabled' -d 'Thinking mode'
complete -c woman -n '__woman_in_model_mode; and __woman_model_subcommand_is set-effort; and __woman_model_no_args' -a 'low high max' -d 'Reasoning effort'
complete -c woman -n '__woman_in_model_mode; and __woman_model_subcommand_is set-model; and __woman_model_no_args' -a '(__woman_cached_models)' -d 'Model'

complete -c woman -n '__woman_in_model_mode; and not __woman_no_model_subcommand' -f
