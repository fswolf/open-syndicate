#!/bin/sh
# Start the original under Xvfb and go from the intro to the mission-brief screen
# of the first territory (whatever DATA/GAME01.DAT holds). `start.sh go` then accepts
# the brief and the team, which starts the mission.
cd /home/claude/dos
if [ "$1" = go ]; then ./x.sh click 80 359; sleep 5; ./x.sh click 80 359; exit; fi
pgrep Xvfb >/dev/null || (Xvfb :9 -screen 0 800x600x24 >/dev/null 2>&1 &)
sleep 1
(DISPLAY=:9 SDL_AUDIODRIVER=dummy nohup dosbox -conf dosbox.conf > dosbox.log 2>&1 &)
sleep 12
./x.sh key space; sleep 2; ./x.sh key space; sleep 6; ./x.sh key space; sleep 4
./x.sh key F2; sleep 4
./x.sh click 80 359; sleep 5
