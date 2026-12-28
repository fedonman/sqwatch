set -eu

program=${0##*/}
log=$SQWATCH_SLURM_LOG/$program

# Prefix each call with argc so even empty arguments and newlines round-trip.
printf '%s\0' "$#" "$@" >> "$log"

case "$SQWATCH_SLURM_SCENARIO" in
    fail-all|fail-"$program") ;;
    fail-first-"$program")
        # With noclobber, only one caller can create this program's marker.
        (set -C; : > "$log.first") 2>/dev/null || return 0
        ;;
    *) return 0 ;;
esac
echo "controller unavailable" >&2
exit "${SQWATCH_SLURM_EXIT:-1}"
