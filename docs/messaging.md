# Messaging

How rooms, threads, calls and notices work, and why.

## Rooms

| Kind | Who can read it | Who can add people |
|---|---|---|
| **Open** | Everyone in the company, also people who join later | Everyone is in it |
| **Private** | People who were added, with all that was said before | Anyone inside |
| **Direct** | Two people, for good | Nobody. A third person needs a private room |
| **Ask Teamspace** | You | Nobody |

A room never changes between open and private, so nobody's words change hands later. The person who made a room, owners and admins inside it can rename it and remove people. Anyone can leave a room, and join an open one again.

Each room says which agents may work in it. An agent answers when someone writes `@claude`, and it reads only what everybody in that room can already see. **Agents never read direct messages.** They cannot be called there, and their search leaves those rooms out.

## From one screen to another

1. The screen gives each message its own id, so a second try after a bad connection posts it once.
2. The server saves it, and PostgreSQL gives it the next number. Every screen sorts by that number, so all people see the same order.
3. When it is saved, and not before, PostgreSQL tells every copy of the server. Each tells the screens that may see the room.
4. The news holds only ids. Each screen then asks for the text with its own rights. So a mistake in step 3 cannot show anyone's words.
5. A room shows 60 messages at a time. Answers in threads load when you open the thread.
6. After a break, a screen loads the newest page again. If it missed more than a page, it starts from there instead of hiding a gap.

[Speed](performance.md) has the measurements.

## Threads

A thread is one level deep: an answer to an answer joins the same thread. New answers do not make the room unread. They tell the people in the thread, and the notice opens that thread, also when it began long ago. An agent that is asked in a thread reads only that thread and answers there. That keeps the room readable and costs fewer tokens.

## Calling people

| You write | Who is called |
|---|---|
| `@Maya`, picked from the list | That Maya. The list shows full names when two share one |
| `@Maya`, only typed | Every Maya in the room |
| `@everyone` | All people in the room |
| `@claude`, `@chatgpt`, `@grok` | That agent, if it is connected |

Someone who cannot read the room is not called, so a name can never leak a private room. An email address is not a call.

## Notices

What you hear about is separate from how you hear it. That is the main lesson that [Slack wrote down](https://slack.engineering/how-slack-rebuilt-notifications/) after rebuilding its own.

| You are told when | In Settings |
|---|---|
| Someone calls you, writes to you directly, or answers in your thread. An agent you asked is done | Someone mentions me |
| An agent has a draft that waits for your yes, or nears its limit | An agent needs my yes |
| Finished work waits for a review | Something is ready to review |
| An agent stopped at a decision | A decision is in danger |

- One message makes at most one notice for each person, and never one for yourself.
- **For you** in the sidebar shows while something is unread, and lists the newest 50.
- **Each room** has its own choice: every message, only your name, or nothing. You find it under the plus button at the top of the room.
- You see it in the app. If you look at something else, your browser shows it, once you allow that. Notices for the same room replace each other.
- **Quiet hours** hold everything back except an agent that waits for you.
- A message counts as read when it is on a screen in front of you, not in a hidden tab. Your other devices then forget the count too.

Phone and email are not ready. [A branch](branches.md#features-to-build) is open for them.

## Your own words

You can edit and delete your own messages. An edited one says so. Search, notices and agent work forget the old words. If others answered a message you delete, their answers stay and yours says that it was deleted. Nobody can change another person's words, not even an owner.
