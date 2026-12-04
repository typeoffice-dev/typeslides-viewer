#!/bin/zsh
# Runs the desktop lane only while nobody uses this machine.
#
#   testing/e2e/desktop/watch.sh <events file> <log> [--limit <hours>] -- <run.sh arguments>
#
# LANE names another command to run in place of run.sh --take-focus, and GATE another idle time
# in seconds than 600 (a dry run of the watcher).
# It reads the HID idle time every 60 s, for at most --limit hours (default 6), and starts
# run.sh --take-focus with the given arguments once nothing has touched the keyboard or the
# pointer for 600 s. The idle time cannot tell a person from the lane during the run (the
# lane's posted keys count as input), so while the lane runs it watches what only a person
# changes: the pointer (the lane never moves it; a move of more than 2 pt from where the lane
# last saw it, per the events file the driver writes) and the frontmost application (only the
# viewer, an app the driver activated, or the one frontmost when the run began). Either stops
# the run with SIGTERM, which closes the apps it launched, and the wait starts again.
set -u
HERE=${0:A:h}
EVENTS=${1:?the events file}
LOG=${2:?the log}
shift 2
LIMIT=6
if [[ ${1:-} == --limit ]]; then LIMIT=$2; shift 2; fi
[[ ${1:-} == -- ]] && shift
PROBE=$(mktemp -d "${TMPDIR:-/tmp}/typeslides-watch.XXXXXX")/probe
swiftc -O "$HERE/probe.swift" -o "$PROBE"
export TYPESLIDES_E2E_EVENTS=$EVENTS
idle() { ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {print int($NF/1000000000); exit}'; }
say() { print -r -- "$(date '+%H:%M:%S') $*" >> "$LOG"; }
deadline=$(( $(date +%s) + LIMIT * 3600 ))
attempt=0
while (( $(date +%s) < deadline )); do
  i=$(idle)
  # GATE holds only for the first attempt: once a person stopped a run, the next one waits 600 s.
  gate=${GATE:-600}
  (( attempt > 0 )) && gate=600
  if (( i <= gate )); then
    say "waiting, idle ${i}s"
    sleep 60
    continue
  fi
  attempt=$((attempt + 1))
  : > "$EVENTS"
  read -r x0 y0 front0 _ <<< "$("$PROBE")"
  say "idle ${i}s: attempt $attempt starts (pointer $x0,$y0, front pid $front0)"
  if [[ -n ${LANE:-} ]]; then
    zsh -c "$LANE" > "$LOG.run$attempt" 2>&1 &
  else
    "$HERE/../run.sh" --take-focus "$@" > "$LOG.run$attempt" 2>&1 &
  fi
  lane=$!
  why=""
  while kill -0 $lane 2>/dev/null; do
    sleep 1
    read -r x y front exe <<< "$("$PROBE")"
    # Where the lane last saw the pointer: its latest logged event, else the start.
    last=$(tail -n 1 "$EVENTS" 2>/dev/null | sed -n 's/.*pointer=\([-0-9.]*\),\([-0-9.]*\).*/\1 \2/p')
    read -r rx ry <<< "${last:-$x0 $y0}"
    if (( (x - rx) ** 2 + (y - ry) ** 2 > 4 )); then
      why="the pointer moved to $x,$y from $rx,$ry"
    elif (( front != front0 )) && [[ $exe != *typeslides-viewer* ]] \
      && ! grep -q "activate pid=$front " "$EVENTS" 2>/dev/null; then
      why="pid $front ($exe) came to the front"
    fi
    if [[ -n $why ]]; then
      say "attempt $attempt stopped: $why"
      kill -TERM $lane 2>/dev/null
      pkill -TERM -f "testing/e2e/run.mjs" 2>/dev/null
      for _ in {1..30}; do kill -0 $lane 2>/dev/null || break; sleep 1; done
      break
    fi
  done
  wait $lane 2>/dev/null
  if [[ -z $why ]]; then
    say "attempt $attempt finished"
    grep -E "scenarios and|^✖" "$LOG.run$attempt" >> "$LOG"
    say "watch done: $LOG.run$attempt"
    exit 0
  fi
done
say "watch done: no full run within $LIMIT h"
exit 1
