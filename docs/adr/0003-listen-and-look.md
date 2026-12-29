# 3. Listen, and look as well

## The question

How does the program know that a file changed?

## Compared

| Way | For | Against |
| --- | --- | --- |
| Look at all files every few minutes | Misses nothing for long | Several versions between two looks become one, and the drive never rests |
| Only listen to what Windows tells | At once, and costs nothing | If too much happens at once, Windows drops messages. What happens while the program is off is never told |
| The change journal of NTFS | Complete | Needs rights of an administrator, and USB sticks with FAT have none |
| Listen, and look at everything at the start and once an hour | At once, and nothing is missed for longer than an hour | Two ways to test |

In September 2026, an update of Windows [stopped the backups of many people without a word](https://www.windowslatest.com/2026/09/23/microsoft-confirms-windows-11-quietly-stopped-backing-up-your-files-due-to-a-new-bug-in-september-2026-update/). So it is not enough to work. The program has to show that it works.

## Decided

Listen, and look as well. A look at 9,111 files needs 0.1 seconds, because only size and time are compared.

The top line says when the last copy was made. If nothing can be saved for ten minutes, the window opens by itself. If a drive with your files is away, nothing is taken as deleted.
