# 1. One new file for each round

## The question

How are copies written, so that a power cut never costs one that was finished?

## Compared

| Way | For | Against |
| --- | --- | --- |
| A copy of each file in a folder, and a list of them | Very simple, and copies can be opened directly | The list is written again and again. Many small files are slow, and equal content is saved twice |
| SQLite with the content in it | Well tested against power cuts | One file that grows without an end. Copying it to a USB stick means copying all of it each time |
| A hidden git repository | Known tools | Bad with large files, and cleaning up old versions means writing history anew |
| Shadow copies of Windows | Already there | Needs rights of an administrator, and ransomware deletes them first |
| One new file for each round, never changed | Either there or not, and a second place needs only the new files | Joining small files is own work |

An experiment came first. A pretended drive lost, cut or mixed up everything that was not flushed:

| Order of writing | Power cuts | Cuts that lost a finished copy |
| --- | --- | --- |
| One list that is written again, without a flush | 12,000 | 87% |
| New file, flush, rename, flush | 12,000 | 0% |

## Decided

One new file for each round, written as a draft, flushed, renamed, and flushed again.

Microsoft describes that [FlushFileBuffers](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers) writes the data of a file to the device. No official page that I found promises that a *rename* survives a power cut. So the pretended drive promises only what the page says: a flush makes the steps with exactly this name safe, and nothing else.
