# 5. Count changes instead of judging them

## The question

How does the program notice ransomware?

## Compared

| Way | For | Against |
| --- | --- | --- |
| A list of known bad programs or file endings | Clear | Old on the day it is made |
| Look whether content became random | Finds locked files | Photos, films, zip archives and Word files look random as well |
| Guess with a trained model | Modern | Nobody can check why it warned or did not warn |
| Count how many known files change or go in ten minutes | Can be explained in one sentence, and notices slow programs too | Also warns after moving a photo collection by a tool |

## Decided

Count. At least 40 files, and a quarter of all or 400 of them, within ten minutes. New files do not count, and neither do files that were only moved.

A false alarm costs one click on "That was me". A missed one costs nothing at first, because every copy is kept for a week anyway: the alarm is there to tell people early, and to know the moment to go back to.
