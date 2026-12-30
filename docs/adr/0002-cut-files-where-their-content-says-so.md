# 2. Cut files where their content says so

## The question

A presentation of 50 MB is saved twenty times in an evening. How does that not become 1 GB?

## Compared

| Way | For | Against |
| --- | --- | --- |
| The whole file each time | Nothing can go wrong | Needs the most room |
| Differences between two versions | Needs the least room | One damaged version breaks all that come after it |
| Pieces of a fixed size | Simple | One byte more at the beginning moves all pieces, and all are new |
| Pieces that are cut where the content says so | A change makes one or two new pieces, and each version stands alone | A little more to compute |

How strong should pieces be packed? Measured with 9,111 real files, 1.85 GB, that Windows had already read once:

| Level of deflate | Speed | Room |
| --- | --- | --- |
| 1 | 125 MB/s | 1,102 MB |
| 2 | 71 MB/s | 1,055 MB |
| 4 | 54 MB/s | 1,033 MB |

## Decided

Pieces of 32 to 512 kB, cut by the content, with BLAKE3 as their name, packed with level 1. Eight bytes more in the middle of a file of 177 MB need 222 kB.

Deflate is older than its rivals, but Python can read it without any package. That keeps the promise that nobody needs this program to get the files back.
