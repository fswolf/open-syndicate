#!/usr/bin/env python3
"""dosconf.py: the original's configure company screen set beside ours, as
re/dossave.py does it for load and save (and from the same start: the main
menu of a game just begun): the page in every state, then all a saved game
would hold.

    SYNDICATE_DATA=... DOS_C=... python3 re/dosconf.py [again | words]

With `again` the company is called DO IT AGAIN (JOLLY WOLLY in the data disk), the first mission left, and
the debriefing that has a name and a REPLAY on it compared, and where REPLAY
leads; with `words` the screens without a clock in French and in Italian.
"""
import sys, time

import dosmap
import dosmem
import dossave
from dossave import at, back, begin, film, g, held, keys, left, ops, see


def enter():
    """From the main menu, by its first line."""
    dosmap.mouse(320, 140)
    dosmap.click(320, 140)
    film(b"mconfup")
    ops.extend("m 320 140 d 320 140 u p p".split())


def looks(label):
    held(label)
    r = [g.read(0x5E49C + 1047 * p + 0xF, 2) for p in range(8)]
    print("    colours and signs:", *(b.hex() for b in r), g.read(0x5E4AD, 36))


OK, CANCEL, ACCEPT, MENU = (354, 132), (538, 132), (96, 359), (560, 359)
LOGO, COMPANY, PERSON = (440, 75), (440, 99), (440, 123)


def main():
    begin()
    enter()
    at(320, 300)
    see("as come into")
    for where, what in ((LOGO, "COLOUR AND LOGO"), (COMPANY, "COMPANY NAME"), (PERSON, "YOUR NAME"), (ACCEPT, "ACCEPT")):
        at(*where)
        see("the mouse on " + what)
    left(*LOGO)
    see("COLOUR AND LOGO")
    # Back over the first of each, and on.
    left(422, 66)
    see("a colour back")
    left(422, 66)
    left(422, 100)
    see("two, and a sign back")
    left(422, 100)
    left(437, 100)
    see("a click at the left of the last arrow")
    for _ in range(3):
        left(460, 66)
    see("colours on, round")
    left(460, 100)
    left(460, 100)
    left(460, 100)
    see("signs on, round")
    at(*OK)
    see("the mouse on OK")
    at(*CANCEL)
    see("the mouse on CANCEL")
    left(*OK)
    at(320, 300)
    see("settled")
    left(*COMPANY)
    see("COMPANY NAME", cursor=True)
    left(*ACCEPT)
    see("ACCEPT while typing", cursor=True)
    keys(*"wolfpack", "space", *"inc", "Home", "Right", "Delete")
    see("typed", cursor=True)
    keys("End", *"abcdefgh")
    see("typed full", cursor=True)
    left(*CANCEL)
    see("cancelled")
    left(*COMPANY)
    see("what was typed is there again", cursor=True)
    keys(*["End"], *["BackSpace"] * 6)
    left(*OK)
    see("OK")
    left(*PERSON)
    keys(*"ryan")
    see("YOUR NAME", cursor=True)
    keys("Return")
    at(320, 300)
    see("ended with Enter")
    left(*LOGO)
    left(460, 66)
    left(*CANCEL)
    at(320, 300)
    see("a colour not settled")
    left(*MENU)
    back()
    see("the main menu")
    looks("left by MENU: nothing is changed")
    enter()
    at(320, 300)
    see("come into again")
    left(*LOGO)
    for _ in range(3):
        left(460, 66)
    left(422, 100)
    keys("Return")
    left(*COMPANY)
    keys(*"rob", "space", "a", "space", *"bank", "Return")
    left(*PERSON)
    keys(*"ann", "Return")
    at(320, 300)
    see("others")
    left(*ACCEPT)
    back()
    looks("ACCEPT")
    enter()
    at(320, 300)
    see("as it is now")
    left(*PERSON)
    keys("Delete", "Delete", "Delete")
    left(*OK)
    left(*COMPANY)
    keys("Delete")
    keys("Return")
    keys("Return")
    ops.append("p")
    back()
    looks("a name taken away, left with Enter")


def named(company):
    enter()
    left(*COMPANY)
    keys(*(c if c != " " else "space" for c in company.lower()), "Return")
    left(*ACCEPT)
    back()


def again():
    begin()
    named("JOLLY WOLLY" if dossave.REVOLT else "DO IT AGAIN")
    looks("named")
    dossave.tap(0x3C, b"mmap.")
    dossave.mission_left()
    at(320, 300)
    see("the debriefing")
    at(198, 359)
    see("the mouse on REPLAY")
    left(198, 359)
    film(b"mselect.")
    dosmap.count(40)
    ops.extend("count 40 p p".split())
    dosmap.compare([], "the team again", come_in=dossave.IN + ops, days=False)


def words(*tongues):
    begin()
    for n, tongue in tongues:
        # (German and Spanish are programs of their own: DOSLANG has said which.)
        if not dosmem.ALONE:
            g.write(0x5A50D, bytes([n]))
        ops.extend(["lang", str(n), "p", "p"])
        at(320, 300)
        see(f"{tongue}: the main menu")
        enter()
        at(320, 300)
        see(f"{tongue}: configure company")
        at(*PERSON)
        see(f"{tongue}: a line lit")
        for where, what in ((LOGO, "colour and logo"), (COMPANY, "the company's name"), (PERSON, "the player's name")):
            left(*where)
            see(f"{tongue}: {what}", cursor=where is not LOGO)
            left(*CANCEL)
        left(*MENU)
        back()
        dossave.enter()
        see(f"{tongue}: load and save")
        left(*MENU)
        back()


if __name__ == "__main__":
    {"again": again, "words": lambda: words((1, "French"), (2, "Italian")),
     "words1": lambda: words((1, "French")), "words2": lambda: words((2, "Italian")),
     "words3": lambda: words((3, "German")), "words4": lambda: words((4, "Spanish"))}.get(" ".join(sys.argv[1:]), main)()
