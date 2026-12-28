set -eu

program=${0##*/}
log=$SQWATCH_SLURM_LOG/$program
first=false
if [ ! -s "$log" ]; then first=true; fi

# Prefix each call with argc so even empty arguments and newlines round-trip.
printf '%s\0' "$#" "$@" >> "$log"

case "$SQWATCH_SLURM_SCENARIO" in
    fail-all|fail-"$program") ;;
    fail-first-"$program") "$first" || return 0 ;;
    *) return 0 ;;
esac
echo "controller unavailable" >&2
exit "${SQWATCH_SLURM_EXIT:-1}"
