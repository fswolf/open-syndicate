#!/bin/sh
# usage: x.sh key <keys...> | click X Y | shot NAME | wait S
export DISPLAY=:9
W=$(xdotool search --name DOSBox | head -1)
case "$1" in
 key) shift; for k in "$@"; do xdotool windowfocus $W key --delay 120 $k; sleep 0.3; done;;
 click) xdotool mousemove --window $W $2 $3; sleep 0.3; xdotool mousedown 1; sleep 0.15; xdotool mouseup 1;;
 move) xdotool mousemove --window $W $2 $3;;
 shot) import -window root /home/claude/dos/$2.png;;
esac
