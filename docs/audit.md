# Audit report

Version 0.1.0, 30 December 2026. **This audit was done by AI reviewers, not by an outside security company.** Have people test it before you trust it with sensitive data.

## How it was done

AI tools helped to build Teamspace, and separate AI reviewers checked it. They did not take part in building it, worked on a frozen copy, could not change it, and had to show a path through the code for each finding. No person outside the project has reviewed it yet.

| Round | Reviewers | Looked at |
|---|---|---|
| 1 | Four, each with one subject | Accounts and privacy, agents and sending, bugs and tests, the web app |
| 2 | One | The fixes from round 1 |
| 3 | Three, each with one subject | Security and privacy, timing and stacks, messaging and the screens |
| 4 | One | The fixes from round 3 |

Rounds 1 and 2 used [public review instructions](https://github.com/anthropics/claude-plugins-official) by hand. Rounds 3 and 4 used our own questions.

## What was found

No reviewer found a way for one company to read another's data, or a way to send something without its owner's yes. They found the problems below. **All of them were fixed**, except those under [Known risks](#known-risks-we-accept-for-now). "Test" means that a test now fails if the problem returns.

### Rounds 1 and 2: security

| Level | Problem | Fix | Test |
|---|---|---|---|
| High | Huge made-up emails at log in stayed in memory | Emails are checked first. Limits keep short hashes and are cleared each minute | yes |
| High | Made-up password links caused slow work without a limit, which blocked all log in | The link is checked first, tries are limited, the queue is short | yes |
| Medium | An owner who was removed could return through an invite they had made | Their invites end with them. Owners see and cancel open invites | yes |
| Medium | A stranger could lock someone out by guessing | Limits count the caller, not the account. An IPv6 network counts as one | yes |
| Medium | Slow, large requests held memory before log in | Time and size limits, and few large deliveries at once | no |
| Medium | In a private talk, an agent could copy private text to a page everyone reads | It can only write a new private page there | yes |
| Medium | Text from strangers could become a trusted company decision without a warning | Suggestions carry a mark and a warning, and stay on one line | yes |
| Medium | One company could block GitHub news for all others (found in round two) | Seats for each company, and a wait | no |
| Low | A log in that was in progress survived a password change | A session starts only if the password is still the same | no |
| Low | Work of a removed person went on | Checked before each step | yes |
| Low | One person could take every live screen | At most 20 for each person | yes |
| Low | Log out did not close open screens at once | They close at once | yes |
| Low | Stop did not stop tools the model had already asked for | Checked before each tool | yes |
| Low | Some tokens were not counted | Broken answers count, and missing numbers are estimated | yes |
| Low | A mail server name could change to a private address after the check | We connect to the checked address | no |
| Low | An Azure address for internal services counted as public | Blocked | yes |
| Low | The app container was given the database administrator's password (round two) | Removed | no |

### Rounds 1 and 2: correctness and speed

| Problem | Fix | Test |
|---|---|---|
| Asking for a second check during the first could leave "Checking…" for ever | The newer request replaces the older job | yes |
| Search read every message, 2.6 seconds with a million | A word index. A rare word now takes under 0.05 seconds | measured |
| Slow agents could delay an approved message until its approval ran out. The first fix did nothing, and round two noticed | One worker only sends | yes |
| Words came in a flood after a pause | Fixed pace | no |
| A short database problem looked like someone pressing Stop | It is tried again, and logged | no |
| A broken model answer ended the run | It is asked for again, up to four times | yes |
| An agent could cut the end off a very long page | It cannot replace what it cannot see | no |
| All screens loaded at once after a break | Random waits, and a small number at a time | no |
| A dead database connection could stop live updates unnoticed | A beat every 30 seconds | no |
| Requests were cut when the server stopped | Up to 20 seconds to finish | by hand |
| Many suggestions could push saved decisions out of an agent's view | Read separately | no |
| A lost job lease was not noticed when the database failed | The worker stops in time | no |

### Rounds 1 and 2: web app

| Problem | Test |
|---|---|
| The draft on screen could change to another one just before Approve was pressed | yes |
| Typing was lost when leaving a room, page or draft | yes |
| Part of the screen could stop updating | no |
| A changed message after a failed send was dropped | yes |
| A message sent just before leaving a room could be sent again (round two) | yes |
| Unread counts stayed, and new people never got them | yes |
| A removed person still saw the page | yes |
| Approving a rejected draft always failed | no |
| Long answers ran off the screen, narrow windows were hard to use | no |
| Failures were hidden in six places | no |
| The keyboard lost its place after a window or question closed | yes |
| Nobody could be added to a private room later | no |

### Round 3: security and privacy

| Level | Problem | Fix | Test |
|---|---|---|---|
| High | One strange email stopped a person's mail for good, and could use up all tokens | Hidden characters are removed, each email is saved on its own, and waits grow | yes |
| Medium | Agents could read direct messages, though Settings said never | They cannot be called there, and their search leaves them out | yes |
| Medium | Sharing a page also showed what it said before | Versions from before are hidden, by the database too | yes |
| Medium | Disconnecting Gmail could be undone by a look in progress | A look can only update the connection it began with | yes |
| Medium | A stranger's email could change what happened to other emails | One request for each email. If the model fails, the person sees the email | yes |
| Medium | An admin who lost the role could return through an invite | Those invites end | yes |
| Medium | An admin could send everyone's questions and email to another address | Only owners choose addresses, and the log shows them | yes |
| Medium | One company could keep every agent busy | A share for each company, three jobs for each person, 20 minutes for each run | yes |
| Medium | One person could fill the shared work list | A limit for the list, and for changes in a minute | no |
| Medium | A stranger could claim a new cloud server first | The first sign-up needs a one-time link | yes |
| Low | Usage and the log showed who connected a mailbox | Both are gone, and members see only their own usage | no |
| Low | The Gmail password of a removed person stayed | Deleted with their emails | no |
| Low | The spending limit let the first request through | It is checked before | yes |
| Low | Resuming a task ran it with the admin's rights | It goes on as the person who asked | yes |
| Low | Deleted words stayed in notices and in questions to agents | They are gone there too | yes |
| Low | A stranger could use up someone's tries for a sign-up code | Tries count for each caller | yes |

### Round 3: timing and lost work

| Problem | Fix | Test |
|---|---|---|
| New email was lost when the model gave no usable answer | Then the person sees it unsorted | yes |
| With more than 40 new emails, some were skipped. A new password read old ones twice | Oldest first, and each email is saved once | yes |
| Saving a page could cover a colleague's words | The editor saves the version it began with, or says that there is a newer one | no |
| Two screens could answer one email twice, or undo each other's changes | A lock for sending, and a check for the copy that was changed | yes |
| Changing one setting could reset another | Only the change is sent | yes |
| After 2,000 records, new work did not show | The newest are shown | no |
| An answer could go blank halfway | Fixed | no |
| A task that was paused and started again could run twice | The old worker checks that the task is still its own | no |
| The export left things out without saying so | It holds everything | no |

### Round 3: messaging and screens

| Problem | Fix | Test |
|---|---|---|
| Deleting a message deleted the answers of others | They stay | yes |
| Answers to old messages did not show | Threads load on their own, and a notice opens them | yes |
| Unread counts came back, and hidden tabs marked messages as read | Counts follow what is on a screen in front of you | yes |
| Reply, Edit and Delete could not be reached with the keyboard | They can, and the list of names works with arrows, Enter and Escape | yes |
| Notices that were missed could not be found again | A list, **For you** | yes |
| Unticking someone in a room did nothing | It removes them | no |
| Agents that were not in the room, or not connected, stayed silent without a word | Teamspace says so | no |
| No choice for each room, and two people with one first name could not be told apart | Both exist | yes |
| A screen reader read the whole room aloud | It reads the new message | no |
| About fifteen texts promised what Teamspace does not do, or came from the sample company | Corrected, or shown only in the sample | no |

### Round 4: the fixes from round 3

The last reviewer found two repairs that did not hold in real use, and twelve smaller points. All are fixed.

| Problem | Fix | Test |
|---|---|---|
| Deleting a company failed when it had messages | Everything in it goes. The test now uses a company that was really used | yes |
| Owners could not change a room that someone else made | The database allows it too | yes |
| Unread counts still came back until the next message | The room list loads again | by hand |
| A new key for an agent removed its price, and so its limit | What is left empty stays | yes |
| Reading many emails kept workers busy, and a restart lost the work | Ten at a time, two mailboxes at once, and questions go first | no |
| A thread could open in the wrong room | It belongs to its room | no |
| The story in the sample company broke at the second step | Fixed | by hand |
| An answer sent at the moment of a delete was lost | A lock | no |
| Deleting was slow in large companies | Indexes | no |
| Opening a room hid notices about its threads | Only the exact place is marked | yes |
| An old list could remove someone who had just joined | Only named people are removed | yes |
| Agents went on after the question or the person was gone | They stop | yes |
| Two workers could both take the last place | One takes at a time | no |

## Automatic checks

| Check | Result |
|---|---|
| Compiler and Clippy, with unsafe code, panics and unchecked indexes forbidden | no warnings |
| TypeScript strict and ESLint, with accessibility rules | no warnings |
| Server tests, most on a real PostgreSQL | 182 passed |
| Web tests | 14 passed |
| Journeys in a real browser | 9 passed |
| Every screen of the first look against its design, light and dark | 86 of 92 pictures differ by at most 0.15% of their points. The rest are explained below |
| Breaking the approval rules and the agent loop on purpose, 95 ways, in round 1 | 77 noticed, 4 not, 14 did not compile |
| Known unsafe packages, licences (`cargo deny`, `npm audit`) | none |
| Search for keys in the git history | none |
| Terraform and Compose files | correct syntax |

One package, `chrono`, was reported as no longer maintained during the work and was replaced.

The four breaks that no test noticed: a failed tool not being marked as failed for the model, and three in adding up small token numbers.

These pictures were compared before the app got its present name. The look was then made new in January 2027. Those screens were checked by eye, not point by point.

The six pictures: on a phone, the log in page in the dark breaks its last line in another place (6.4%). Two settings pages show the right name in a menu where the design showed a wrong one (0.5%). The Stop button is round, not oval (0.3%).

## What was not checked

- **A real model, Gmail, GitHub, GitLab or mail server.** Stand-ins were used. The first real use may show differences.
- **The container.** The image has not been built, because the place where this was built cannot reach the image registries. The same steps were done by hand from a clean copy. The checks on GitHub will run the real ones.
- **AWS, Azure and Google Cloud.** Nothing was started there.
- **People.** No outside tester, no one who uses a screen reader, and no real phone.
- **Size.** Nothing above 10,000 screens on one server.

## Known risks we accept for now

- No two-step log in.
- An owner or admin decides which company's model reads email and questions. Mailbox owners are not asked again when that changes.
- Backups made by the cloud setup hold the database and its key together.
- Calling everyone in a room of many hundreds sends one notice for each person. This was not measured.
- A clever text from outside can still influence what an agent writes. A person reads it before it leaves.
- Limits against guessing count in each copy of the server.
- In a very large company, a very common search word compares only the newest 5,000 matches.
