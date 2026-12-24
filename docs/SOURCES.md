# Sources

- K7JAR, TM-D700A/E Serial Port Commands: https://www.qsl.net/k7jar/pages/D700Cmds.html
- F6DQM (Gabriel Rivat), TMD-700 Programming Protocol: https://www.radioamatore.info/attachments/058_TMD-700-Programming-Protocol.pdf
- N0RMO (Jim Gill) TM-D700A serial commands, mirrored by ON7LDS
- Kenwood TM-D700A/E Instruction Manual and Specialized Communications manual (B62-1273-20)
- KE4PJW, KWControlHead (head-to-body protocol decode with an inline tap): https://github.com/ke4pjw/KWControlHead. Used as a cross-check; every claim used here was tested on the radio first.
- pytmd700 (n1ywb), Python 2 reference implementation
- Hamlib `rigs/kenwood/th.c`, `tmd700.c` (shared with other Kenwood handhelds: hints only)

The Kenwood and other PDFs are in `manuals/` on the developer machine. That folder is git-ignored on purpose (copyrighted), so a fresh clone will not have it. See `manuals/README.md`.
