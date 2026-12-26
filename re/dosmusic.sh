#!/bin/sh
# Capture the music card's writes of a fresh first mission from before it starts
# (DOSBox's raw OPL capture, for re/dromatch.py). Run from the DOSBox directory
# the other dos-*.sh scripts are set up in.
#   dosmusic.sh NAME WAIT [lose | win | swap A B | seq N FILE | off | on | -- SECONDS]...
# After WAIT seconds of the mission: "lose" and "win" set the outcome byte and the
# word that calls for the tune of the end; "swap A B" changes two tunes' handles over
# (so the tune of the end is another sequence); "seq N FILE" puts FILE's events in place of
# tune N's (dosseq.py); "off" and "on" are the music's
# switch (F2). "-- SECONDS" waits; the capture ends after the last.
# The capture is left in cap/NAME.dro.
cd /home/claude/dos
M=/home/claude/open-syndicate/re/dosmem.py
name=$1; first=$2; shift 2
kill $(pgrep -x dosbox) 2>/dev/null; sleep 1
rm -f cap/main_*.dro
CONF=dosbox-snd.conf ./start2.sh
export DISPLAY=:9
setxkbmap -option srvrkeys:none
W=$(xdotool search --name DOSBox | head -1)
xdotool windowfocus $W key --delay 200 ctrl+alt+F7; sleep 1
./start2.sh go
sleep $first
while [ $# -gt 0 ]; do
  case "$1" in
    lose) python3 $M poke 0x60afc 05 0x5c354 01000000 >/dev/null;;
    win) python3 $M poke 0x60afc 03 0x5c354 01000000 >/dev/null;;
    seq) python3 $(dirname $M)/dosseq.py $2 $3; shift 2;;
    off) python3 $M poke 0x60b4d 00 >/dev/null;;
    on) python3 $M poke 0x60b4d 01 >/dev/null;;
    swap) # the handles of two tunes changed over
      a=$(python3 $M peek $((0x61e0c + 4*$2)) 4 | awk '{print $2$3$4$5}')
      b=$(python3 $M peek $((0x61e0c + 4*$3)) 4 | awk '{print $2$3$4$5}')
      python3 $M poke $((0x61e0c + 4*$2)) $b $((0x61e0c + 4*$3)) $a >/dev/null; shift 2;;
    --) sleep $2; shift;;
  esac
  shift
done
xdotool windowfocus $W key --delay 200 ctrl+alt+F7; sleep 1
mv cap/main_000.dro cap/$name.dro; ls -la cap/$name.dro
