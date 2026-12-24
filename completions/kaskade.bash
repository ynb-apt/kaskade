# bash-Vervollständigung für kaskade.
# Installieren: sudo install -Dm644 kaskade.bash /usr/share/bash-completion/completions/kaskade
# (oder für dich allein: ~/.local/share/bash-completion/completions/kaskade)

_kaskade_profiles() {
    # Profilnamen aus ~/.config/kaskade/profiles.conf (Abschnitte „[Name]“), dazu die Nummern 1–n.
    local f="$HOME/.config/kaskade/profiles.conf" n
    [[ -r $f ]] || return
    sed -n 's/^[[:space:]]*\[\(.*[^[:space:]].*\)\][[:space:]]*$/\1/p' "$f" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//'
    n=$(grep -c '^[[:space:]]*\[.*[^[:space:]].*\][[:space:]]*$' "$f")
    ((n > 0)) && seq 1 "$n"
}

_kaskade() {
    local cur=${COMP_WORDS[COMP_CWORD]} prev=${COMP_WORDS[COMP_CWORD-1]}
    COMPREPLY=()
    case $prev in
        --configs | --tor-browser)
            mapfile -t COMPREPLY < <(compgen -d -- "$cur")
            return
            ;;
        --socks-port | --control-port | --http-port | --countries | --per-country | --entry | --middle | --exit | --exclude)
            return
            ;;
        --user)
            mapfile -t COMPREPLY < <(compgen -u -- "$cur")
            return
            ;;
        --marker)
            mapfile -t COMPREPLY < <(compgen -W "braille halfblock dot" -- "$cur")
            return
            ;;
        --lang)
            mapfile -t COMPREPLY < <(compgen -W "de en es fr" -- "$cur")
            return
            ;;
        --profile)
            # Namen dürfen Leerzeichen enthalten: zeilenweise vergleichen, dann maskieren.
            local name
            while IFS= read -r name; do
                [[ $name == "$cur"* ]] && COMPREPLY+=("$(printf '%q' "$name")")
            done < <(_kaskade_profiles)
            return
            ;;
    esac
    local opts="-c --connect --profile --entry --middle --exit --exclude --headless --user
        --configs --socks-port --control-port --http-port --tor-browser --marker --lang
        --allow-tor-without-vpn --setup-mullvad --countries --per-country --doctor -V --version -h --help"
    mapfile -t COMPREPLY < <(compgen -W "$opts" -- "$cur")
}

complete -F _kaskade kaskade
