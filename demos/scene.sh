#!/usr/bin/env bash
# A 3D scene described in-band (docs/SCENE.md), in the termmd it is run in:
# a box, a cylinder standing on it, a sphere going up and down and a cone
# turning, drawn by termmd in a pane beside this text. Every request is
# printed as it is sent.
#
# Needs a termmd built with scenes (PLAN.md M16; its `scenes` feature, on by
# default, draws them itself). Then: demos/scene.sh. A termmd built without
# it needs a helper: TERMMD_SCENE_HELPER=~/github/view4d/target/release/view4d
#
# Drag in the pane to turn it, the wheel zooms, f fits. Click a part: the
# click comes back to this script as a reply on its input, and is printed.
# q (here, in the shell's text) ends it and closes the scene. With the
# keyboard in the pane (after a click there), q or Escape gives it back to
# the shell first. Run without a terminal to read from, it leaves the scene;
# `demos/scene.sh close` removes it.
set -euo pipefail

S=demo

send() {
    printf '\e[1m3d;%s\e[0m\n' "$1"
    printf '\e]7701;3d;%s\e\\' "$1"
}

if [ "${1:-}" = close ]; then
    send "close;space=$S"
    exit
fi

# Is this termmd one with scenes? It answers `?`; an older one doesn't.
answer=""
if [ -t 0 ]; then
    old=$(stty -g)
    stty raw -echo min 0 time 5
    printf '\e]7701;3d;?\e\\'
    answer=$(dd bs=256 count=1 2>/dev/null | tr -d '\033\\' || true)
    stty "$old"
fi
case $answer in
    *"3d;ok"*) echo "termmd: ${answer#*3d;}" ;;
    *)
        echo "This terminal doesn't answer 3D scene requests: run it in a termmd built with M16."
        exit 1
        ;;
esac
case $answer in
    *lib=none*) echo "(no library of parts yet: a termmd without scenes needs TERMMD_SCENE_HELPER, or view4d on the PATH)" ;;
esac

send "open;space=$S;place=right;w=50%;h=24;events=pick"
send "put;space=$S;id=base;def=box;length=80;width=60;height=10;colour=#3b6ea5"
send "put;space=$S;id=post;def=cylinder;diameter=12;height=40;at=40,30,10;colour=#c9a227"
send "put;space=$S;id=ball;def=sphere;diameter=20;at=15,15,25;colour=#d1495b"
send "put;space=$S;id=cone;def=cone;diameter_bottom=20;diameter_top=0;height=25;at=65,15,10;colour=#66a182"
send "track;space=$S;id=bob;target=ball.at.z;keys=0:25,1.5:55,3:25;ease=smooth;loop=repeat"
send "put;space=$S;id=arm;def=box;length=30;width=4;height=4;at=40,30,50;normal=0,0,1;colour=#edae49"
send "track;space=$S;id=spin;target=arm.spin;keys=0:0,4:360;loop=repeat"
send "play;space=$S"
echo
echo "Drag in the pane to turn it; the wheel zooms; f fits. Click a part to pick it."
echo "q here ends this and closes the scene."
echo "(Clicked in the pane? q or Escape there gives the keyboard back first.)"
[ -t 0 ] || exit 0

# Replies arrive on the input as ESC ] 7701 ; 3d ; pick ; ... ESC \.
old=$(stty -g)
trap 'stty "$old"; printf "\e]7701;3d;close;space=%s\e\\" "$S"' EXIT
stty raw -echo
while IFS= read -r -n 1 c; do
    case $c in
        q) break ;;
        $'\e')
            IFS= read -r -d '\' seq || break
            case $seq in
                *"3d;pick;"*)
                    id=${seq#*id=}; id=${id%%;*}
                    at=${seq#*at=}; at=${at%%;*}
                    printf 'picked \e[1m%s\e[0m at %s\r\n' "$id" "$at"
                    ;;
            esac
            ;;
    esac
done
