# Speed

Measured on 30 December 2026 with the release build, on one machine with 2 processors and 8 GB of memory. The database and the test program ran on the same machine, without HTTPS. Real networks add their own time.

## Open screens

`./scripts/load-test <address> <screens> 20`, with 100 messages a second and 20 screens in each company.

| Open screens | Most memory | Message saved, 99% | Message on a screen, 99% | Arrived |
|---:|---:|---:|---:|---:|
| 1,000 | 145 MB | 8.6 ms | 8.6 ms | 40,020 of 40,020 |
| 5,000 | 184 MB | 7.7 ms | 7.9 ms | 40,020 of 40,020 |
| 10,000 | 267 MB | 7.9 ms | 7.8 ms | 40,020 of 40,020 |

The row for 5,000 was measured with the final version. The other two rows, and the table below, are from earlier the same day, before threads and notices.

The times start when the message leaves the test program. Memory includes the space for password checks, which happen while accounts are made.

## One million messages in one company

| Request | Time |
|---|---:|
| Search for a rare word | 8 to 40 ms |
| Search for a word in every tenth message | 0.3 to 0.9 s |
| Search for a word in every message | 1.3 s |
| Open a room | 9 ms (debug build) |
| List rooms with unread counts | 5 to 10 ms |

## What this does not show

- Nobody has tested more than 10,000 screens, several copies of the server, or HTTPS.
- Every change passes through one PostgreSQL database as a notification. That will be the first limit for a very large service. See [Architecture](architecture.md#growing-past-one-database).
- The speed of an answer depends on the model. Teamspace cannot make it faster. It shows the words as they arrive.
