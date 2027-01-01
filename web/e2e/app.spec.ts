/** Real journeys through the app, in a real browser, on a real server. */
import { createServer, type Server } from 'node:http';
import { type AddressInfo } from 'node:net';
import { expect, test, type Browser, type Page } from '@playwright/test';

/** Stands in for Claude, so the test needs no key and costs nothing. */
let claude: Server;
let base = '';
const answers: object[][] = [];
const text = (t: string) => [
  { type: 'message_start', message: { usage: { input_tokens: 900 } } },
  { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
  ...t.split(/(?<= )/).map((w) => ({ type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: w } })),
  { type: 'message_delta', delta: { stop_reason: 'end_turn' }, usage: { output_tokens: 60 } },
];
const tool = (name: string, input: object) => [
  { type: 'message_start', message: { usage: { input_tokens: 700 } } },
  { type: 'content_block_start', index: 0, content_block: { type: 'tool_use', id: 't', name, input: {} } },
  { type: 'content_block_delta', index: 0, delta: { type: 'input_json_delta', partial_json: JSON.stringify(input) } },
  { type: 'message_delta', delta: { stop_reason: 'tool_use' }, usage: { output_tokens: 40 } },
];

test.beforeAll(async () => {
  claude = createServer((_, res) => {
    const events = answers.shift() ?? text('Done.');
    res.writeHead(200, { 'content-type': 'text/event-stream' });
    const next = () => {
      const e = events.shift();
      if (!e) return void res.end();
      res.write(`data: ${JSON.stringify(e)}\n\n`);
      setTimeout(next, 30);
    };
    next();
  });
  await new Promise<void>((r) => claude.listen(0, '127.0.0.1', r));
  base = `http://127.0.0.1:${(claude.address() as AddressInfo).port}`;
});
test.afterAll(() => claude.close());

const shot = (page: Page, name: string) => (process.env['SHOTS'] ? page.screenshot({ path: `${process.env['SHOTS']}/${name}.png` }) : null);

/** Fails the test when the browser reports a problem. */
const watch = (page: Page) => {
  const wrong: string[] = [];
  page.on('console', (m) => { if (m.type() === 'error' && !/40[134]|422/.test(m.text())) wrong.push(m.text()); });
  page.on('pageerror', (e) => wrong.push(String(e)));
  return wrong;
};
const call = async (page: Page, method: 'post' | 'put', path: string, data: object) => {
  const r = await page.request[method](`/api${path}`, { headers: { 'x-teamspace': '1' }, data });
  expect(r.ok(), `${path}: ${await r.text()}`).toBe(true);
  return (await r.json()) as Record<string, string>;
};
let company = 0;
/** Signs up through the real forms, and leaves the browser in the app. */
async function start(page: Page, name = 'Priya Shah') {
  company += 1;
  const email = `owner${Date.now()}${company}@team.example`;
  await page.goto('/#/signup');
  await page.getByLabel('Work email').fill(email);
  await page.getByLabel('Password').fill('three random words');
  await page.getByRole('button', { name: 'Create account' }).click();
  await page.getByLabel('Your name').fill(name);
  await page.getByRole('button', { name: 'Shape 3' }).click();
  await page.getByRole('button', { name: 'Continue' }).click();
  await page.getByLabel('Company or project').fill('Mendwell');
  await page.getByRole('button', { name: 'Continue' }).click();
  await page.getByRole('button', { name: 'Skip for now' }).click();
  await page.getByRole('button', { name: 'Skip for now' }).click();
  await expect(page.getByRole('heading', { name: 'Mendwell is ready' })).toBeVisible();
  await page.getByRole('button', { name: 'Open Teamspace' }).click();
  await expect(page.getByRole('heading', { name: 'Start with your goal' })).toBeVisible();
  await page.getByRole('button', { name: 'Ask an agent' }).click();
  await expect(page.getByText(`Hello ${name.split(' ')[0] ?? ''}. What needs doing?`)).toBeVisible();
  return email;
}
/** A second person, in a browser of their own. */
async function join(page: Page, browser: Browser, name: string) {
  const { link } = await call(page, 'post', '/invites', { email: `${name.toLowerCase()}${Date.now()}@team.example`, role: 'member' });
  const other = await (await browser.newContext()).newPage();
  await other.goto(new URL(link ?? '').hash);
  await other.getByLabel('Choose a password').fill('another three words');
  await other.getByRole('button', { name: 'Accept the invite' }).click();
  await other.getByLabel('Your name').fill(`${name} Lind`);
  await other.getByRole('button', { name: 'Join Mendwell' }).click();
  await expect(other.getByRole('button', { name: 'Ask an agent' })).toBeVisible();
  return other;
}
/** Opens a page from the bar at the top. */
const tab = (page: Page, name: string) => page.getByRole('navigation', { name: 'Pages' }).getByRole('button', { name: new RegExp(`^${name}`) }).click();
/** Opens a room or a person from the list under Rooms. */
const room = async (page: Page, name: string | RegExp) => {
  await tab(page, 'Rooms');
  await page.getByRole('navigation', { name: 'Conversations' }).getByRole('button', { name }).click();
};
const say = async (page: Page, text: string) => {
  await page.getByLabel('Message', { exact: true }).fill(text);
  await page.getByLabel('Message', { exact: true }).press('Enter');
};

test('from sign up to an approved email', async ({ page }) => {
  const wrong = watch(page);
  await start(page);
  await call(page, 'put', '/connections/anthropic', { key: 'test-key', model: '', base });
  await page.getByRole('button', { name: 'More pages' }).click();
  await page.getByRole('menuitem', { name: 'Decisions' }).click();
  await page.getByRole('button', { name: 'Save the first one' }).click();
  await page.getByLabel('What you decided').fill('NDAs last two years');
  await page.getByLabel('Why').fill('Partners’ lawyers refuse five');
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('rowheader', { name: 'NDAs last two years' })).toBeVisible();

  answers.push(
    tool('search', { words: 'NDA' }),
    tool('draft_email', { to: 'elena@halden.example', subject: 'The NDA', body: 'Hi Elena,\n\nHere is our NDA. It lasts two years.\n\nPriya' }),
    text('The email to Elena is ready for your yes. It says the NDA lasts **two years**, which matches your saved decision.'),
  );
  await say(page, 'Email Elena the NDA');
  await page.getByRole('button', { name: /Thought for/ }).click();
  await expect(page.getByText('Prepared an email')).toBeVisible();
  await page.locator('.cards').getByText('The NDA').click();
  await expect(page.getByLabel('To', { exact: true })).toHaveValue('elena@halden.example');
  await page.getByLabel('Prepared email').fill('Hi Elena,\n\nHere is our NDA.\n\nPriya');
  await page.getByRole('button', { name: 'Approve and send' }).click();
  // No mail account is connected, so it must say so and not pretend.
  await expect(page.getByText(/email is not connected/)).toBeVisible();
  await expect(page.getByLabel('Prepared email')).toHaveValue('Hi Elena,\n\nHere is our NDA.\n\nPriya');
  await shot(page, 'draft');
  expect(wrong).toEqual([]);
});

test('two people talk, call each other and answer in a thread', async ({ page, browser }) => {
  const wrong = watch(page);
  await start(page);
  const maya = await join(page, browser, 'Maya');
  await room(page, 'General');
  await page.getByLabel('Message', { exact: true }).fill('Can you look, @Ma');
  // The keyboard is enough: Enter takes the marked name, and does not send yet.
  await expect(page.getByRole('option', { name: 'Maya' })).toHaveAttribute('aria-selected', 'true');
  await page.getByLabel('Message', { exact: true }).press('Enter');
  await expect(page.getByLabel('Message', { exact: true })).toHaveValue('Can you look, @Maya ');
  await page.getByLabel('Message', { exact: true }).press('Enter');
  await expect(maya.locator('.toast')).toContainText('Priya mentioned you');
  await expect(maya.getByRole('button', { name: 'For you 1 new' })).toBeVisible();
  await room(maya, /General/);
  await maya.locator('.message', { hasText: 'Can you look' }).hover();
  await maya.getByRole('button', { name: 'Reply', exact: true }).click();
  await say(maya, 'Yes, after lunch');
  await expect(maya.locator('.answers')).toContainText('Yes, after lunch');
  await page.getByRole('button', { name: '1 reply' }).click();
  await expect(page.locator('.answers')).toContainText('Yes, after lunch');
  // Reading it clears the count, also after going somewhere else.
  await expect(maya.getByRole('button', { name: /For you/ })).toHaveCount(0);
  await page.getByRole('button', { name: 'Close thread' }).click();

  await say(page, 'A typo hear');
  await expect(maya.locator('.log').getByText('A typo hear')).toBeVisible();
  await page.locator('.message', { hasText: 'A typo hear' }).hover();
  await page.locator('.message', { hasText: 'A typo hear' }).getByRole('button', { name: 'Edit' }).click();
  await page.getByLabel('Edit your message').fill('A typo here');
  await page.getByLabel('Edit your message').press('Enter');
  await expect(maya.locator('.log').getByText('A typo here')).toBeVisible();
  await page.locator('.message', { hasText: 'A typo here' }).hover();
  await page.locator('.message', { hasText: 'A typo here' }).getByRole('button', { name: 'Delete' }).click();
  await expect(maya.locator('.log').getByText('A typo here')).toBeVisible();
  await page.getByRole('button', { name: 'Press again to delete' }).click();
  await expect(maya.locator('.log').getByText('A typo here')).toHaveCount(0);

  await room(page, 'Maya');
  await expect(page.getByRole('heading', { name: 'Maya', level: 2 })).toBeVisible();
  await say(page, 'Just for you');
  await expect(maya.getByRole('navigation').getByRole('button', { name: /Priya.*1 new/ })).toBeVisible();
  expect(wrong).toEqual([]);
});

test('a private room, and words that survive a visit elsewhere', async ({ page, browser }) => {
  await start(page);
  const maya = await join(page, browser, 'Maya');
  await tab(page, 'Rooms');
  await page.getByRole('button', { name: 'New room' }).click();
  await page.getByLabel('Name').fill('Deal');
  await page.getByText('Only people I pick').click();
  await page.getByRole('button', { name: 'Create room' }).click();
  await expect(page.getByText('Pick at least one person')).toBeVisible();
  await page.getByRole('checkbox', { name: /Maya/ }).check();
  await page.getByRole('button', { name: 'Create room' }).click();
  await expect(page.getByRole('heading', { name: 'Deal' })).toBeVisible();
  await page.getByLabel('Message', { exact: true }).fill('half a thought');
  await page.getByRole('button', { name: 'General' }).click();
  await page.getByRole('button', { name: 'Deal' }).click();
  await expect(page.getByLabel('Message', { exact: true })).toHaveValue('half a thought');
  await tab(maya, 'Rooms');
  await expect(maya.getByRole('button', { name: 'Deal' })).toBeVisible();
  await maya.getByRole('button', { name: 'Deal' }).click();
  await maya.getByRole('button', { name: 'People in this room' }).click();
  await maya.getByRole('button', { name: 'Leave room' }).click();
  await expect(maya.getByRole('button', { name: 'Deal' })).toHaveCount(0);
});

test('everything a person can add by hand', async ({ page }) => {
  const wrong = watch(page);
  await start(page);
  const add = async (what: string, fields: Record<string, string>, button: string) => {
    await page.getByRole('button', { name: 'Add something' }).click();
    await page.getByRole('menuitem', { name: what }).click();
    for (const [label, value] of Object.entries(fields)) await page.getByLabel(label, { exact: true }).fill(value);
    await page.getByRole('dialog').getByRole('button', { name: button }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
  };
  await add('Set your goal', { 'The goal in one line': '40 cafés by summer', 'What you count': 'cafés', 'Where you are now': '34', 'Where you want to be': '40', 'By which day': '2030-01-31' }, 'Save');
  await expect(page.getByRole('heading', { name: 'Six more cafés by 31 January' })).toBeVisible();
  await add('Add a move', { 'What to do': 'Call three cafés', 'Why it helps': 'They stopped halfway' }, 'Add');
  await expect(page.getByText('Call three cafés')).toBeVisible();
  await add('Add a contact', { Name: 'Owen Pryce', Organisation: 'Repair Cymru', Group: 'Café leads' }, 'Add');
  await expect(page.getByRole('rowheader', { name: 'Owen Pryce, Repair Cymru' })).toBeVisible();
  await add('Add an agreement', { Company: 'Halden Tools', 'What it covers': 'Customer data', 'When it is needed': 'Before Friday' }, 'Write it');
  await expect(page.getByRole('heading', { name: 'Halden Tools NDA' })).toBeVisible();
  await tab(page, 'Today');
  await expect(page.getByText('Finish the Halden NDA')).toBeVisible();
  await add('New page', { Title: 'Plan' }, 'Create');
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByLabel('Page text').fill('First we **talk**.');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.locator('.paper strong')).toHaveText('talk');
  await expect(page.getByRole('button', { name: 'Version 2' })).toBeVisible();
  expect(wrong).toEqual([]);
});

test('an agreement is written, checked by a colleague, redrafted and signed', async ({ page, browser }) => {
  const wrong = watch(page);
  await start(page);
  await call(page, 'put', '/connections/anthropic', { key: 'test-key', model: '', base });
  const maya = await join(page, browser, 'Maya');
  await page.getByRole('button', { name: 'Add something' }).click();
  await page.getByRole('menuitem', { name: 'Add an agreement' }).click();
  await page.getByLabel('Company', { exact: true }).fill('Halden Tools');
  await page.getByRole('dialog').getByRole('button', { name: 'Write it' }).click();
  await expect(page.getByText('This agreement is empty')).toBeVisible();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByLabel('Page text').fill('## 1. Term\n\nThis agreement lasts five years.');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.locator('.paper').getByText('lasts five years')).toBeVisible();

  const { hash } = new URL(page.url());
  await maya.goto(hash);
  await expect(maya.getByText('This page is not here')).toBeVisible();
  await page.getByRole('button', { name: 'Ask Maya to check' }).click();
  await expect(page.getByText('Maya is reading it')).toBeVisible();
  await maya.reload();
  await expect(maya.locator('.paper').getByText('lasts five years')).toBeVisible();
  await maya.getByLabel('Your notes').fill('Two years, not five; Name both sides');
  await maya.getByRole('button', { name: 'Leave a note' }).click();
  await expect(page.getByText('Maya left two notes')).toBeVisible();

  const id = hash.split('/').pop() ?? '';
  answers.push(
    tool('read_page', { id }),
    tool('edit_page', { id, version: '2', title: 'Halden Tools NDA', body: '## 1. Term\n\nThis agreement between both sides lasts two years.' }),
    text('Both changes are in.'),
  );
  await page.getByRole('button', { name: 'Redraft with the notes' }).click();
  await expect(page.locator('.paper').getByText(/lasts/)).toContainText('two years', { timeout: 20_000 });
  await expect(page.locator('.paper').getByRole('heading', { name: '1. Term' })).toBeVisible();
  await shot(page, 'agreement');
  // Nothing is sent by Teamspace yet, so the button must not say that it is.
  await expect(page.getByRole('button', { name: 'Send for signature' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Mark as sent' }).click();
  await expect(page.locator('.doctop').getByRole('button', { name: 'Edit' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Mark as signed' }).click();
  await expect(maya.locator('.doctop').getByText('Signed', { exact: true })).toBeVisible();
  expect(wrong).toEqual([]);
});

test('a group talks, an outsider sees nothing, and an agent answers everyone', async ({ page, browser }) => {
  await start(page);
  await call(page, 'put', '/connections/anthropic', { key: 'test-key', model: '', base });
  const [maya, tom, ines] = [await join(page, browser, 'Maya'), await join(page, browser, 'Tom'), await join(page, browser, 'Ines')];
  await tab(page, 'Rooms');
  await page.getByRole('button', { name: 'New room' }).click();
  await page.getByLabel('Name').fill('Launch team');
  await page.getByText('Only people I pick').click();
  await page.getByRole('checkbox', { name: /Maya/ }).check();
  await page.getByRole('checkbox', { name: /Tom/ }).check();
  await page.getByRole('button', { name: 'Create room' }).click();
  for (const p of [maya, tom]) {
    await room(p, /Launch team/);
    await expect(p.getByRole('heading', { name: 'Launch team' })).toBeVisible();
  }
  const talk: [Page, string][] = [[page, 'Are we ready for Friday?'], [maya, 'Design is ready'], [tom, 'Code needs a day']];
  for (const [who, words] of talk) {
    await say(who, words);
    for (const p of [page, maya, tom]) await expect(p.locator('.log').getByText(words)).toBeVisible();
  }
  answers.push(text('Not yet. Tom needs a day.'));
  await say(maya, '@claude are we ready?');
  for (const p of [page, maya, tom]) await expect(p.locator('.log').getByText('Not yet. Tom needs a day.')).toBeVisible();
  await tab(ines, 'Rooms');
  await expect(ines.getByRole('button', { name: /Launch team/ })).toHaveCount(0);

  await room(maya, 'Tom');
  await expect(maya.getByRole('heading', { name: 'Tom', level: 2 })).toBeVisible();
  await say(maya, 'Only for you');
  await room(tom, /Maya/);
  await expect(tom.locator('.log').getByText('Only for you')).toBeVisible();
  await expect(page.getByText('Only for you')).toHaveCount(0);
});

test('Today shows the words that leave, and a phone can reach every page', async ({ page }) => {
  const wrong = watch(page);
  await start(page);
  const mail = { kind: 'mail', name: 'Jonas Weber', org: '', address: 'jonas@fieldstone.example', subject: 'Numbers', preview: '', body: 'Could you send them?', why: 'He asked', due: 'Due tonight', task: 'Send Jonas the numbers', reply: { base: 'Hi Jonas, here they are.', short: 'Here.', warm: 'Hello Jonas!' }, doc: null, sent: false };
  await call(page, 'post', '/work', mail);
  await expect(page.getByRole('heading', { name: 'Send Jonas the numbers', level: 1 })).toBeVisible();
  await expect(page.getByRole('region', { name: 'The reply' })).toHaveText('Hi Jonas, here they are.');
  // Words changed under Emails are the ones shown and sent from Today.
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByLabel('Prepared reply').fill('Hi Jonas, my own words.');
  await tab(page, 'Today');
  await expect(page.getByRole('region', { name: 'The reply' })).toHaveText('Hi Jonas, my own words.');
  const sent = page.waitForRequest((r) => r.url().endsWith('/send'));
  await page.getByRole('button', { name: 'Send reply' }).click();
  expect((await sent).postDataJSON()).toEqual({ body: 'Hi Jonas, my own words.' });
  await expect(page.getByText('Connect your email in Settings first')).toBeVisible();

  // The notes of a chart stay hidden until someone points at it.
  const day = new Date().toISOString().slice(0, 8);
  for (const on of [`${day}01`, `${day}02`]) await call(page, 'post', '/work', { kind: 'contact', name: 'Owen', org: '', group: 'Leads', stage: 'sent', on, accepted_on: null, note_ready: false });
  await page.getByRole('button', { name: 'More pages' }).click();
  await page.getByRole('menuitem', { name: 'Outreach' }).click();
  await expect(page.locator('.chart .tip').first()).toBeAttached();
  await expect(page.locator('.chart .tip:visible')).toHaveCount(0);

  await page.setViewportSize({ width: 390, height: 844 });
  // On a phone the chat covers everything, so it can always be closed.
  await page.getByRole('button', { name: 'Close chat' }).click();
  await room(page, 'General');
  for (const name of ['Emails', 'Agreements', 'Code', 'Agents', 'Today']) {
    await tab(page, name);
    await expect(page.locator('.stage h1')).toBeVisible();
    await expect(page.getByRole('region', { name: 'Chat' })).toHaveCount(0);
    expect(await page.evaluate(() => document.documentElement.scrollWidth), name).toBeLessThanOrEqual(390);
  }
  expect(wrong).toEqual([]);
});

test('every settings page opens, in the light and in the dark', async ({ page }) => {
  const wrong = watch(page);
  await start(page);
  await page.getByRole('button', { name: 'Your menu' }).click();
  await page.getByRole('menuitem', { name: 'Settings' }).click();
  for (const name of ['Profile', 'Appearance', 'Notifications', 'Security', 'Company', 'People', 'Agents', 'Connected apps', 'Usage', 'Billing', 'Data and privacy', 'Activity log']) {
    await page.getByRole('navigation').getByRole('link', { name, exact: true }).click();
    await expect(page.locator('.set h1')).toBeVisible();
  }
  await page.getByRole('link', { name: 'Appearance' }).click();
  await page.getByText('Easier at night').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByRole('link', { name: 'Agents', exact: true }).click();
  const pay = page.getByRole('group', { name: 'Spend money' });
  await pay.getByRole('button', { name: 'Always' }).click();
  await expect(page.getByRole('status')).toContainText('always waits for a person’s yes');
  await expect(pay.getByRole('button', { name: 'Ask' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByLabel('Members: Send').selectOption('admin');
  await expect(page.getByRole('status')).toContainText('Saved');
  await page.reload();
  await expect(page.getByLabel('Members: Send')).toHaveValue('admin');
  await page.getByRole('link', { name: 'Activity log' }).click();
  await expect(page.getByText('changed what agents may do or spend')).toBeVisible();
  const file = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download' }).click();
  expect((await file).suggestedFilename()).toBe('activity.csv');
  await page.getByRole('button', { name: 'Blocked' }).click();
  await expect(page.getByText('No rule has stopped an agent.')).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByLabel('Settings page').selectOption('usage');
  await expect(page.getByRole('heading', { name: /spent on agents/ })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  expect(wrong).toEqual([]);
});

test('text from an agent cannot run anything or call home', async ({ page }) => {
  await start(page);
  await call(page, 'put', '/connections/anthropic', { key: 'test-key', model: '', base });
  let left = false;
  await page.route('**evil.example**', (r) => { left = true; return r.abort(); });
  answers.push(text('<img src=x onerror="window.hit=1"> ![a](https://evil.example/p.png) [b](javascript:window.hit=1) done'));
  await say(page, 'hello');
  await expect(page.locator('.log').getByText('done')).toBeVisible();
  await page.getByText('b', { exact: true }).click();
  expect(await page.evaluate(() => 'hit' in window)).toBe(false);
  expect(left).toBe(false);
});
