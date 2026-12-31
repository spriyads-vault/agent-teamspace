-- The work a company keeps an eye on: emails, agreements, outreach, its goal
-- and reviews. Also profiles, admins, direct messages and what agents may do.

alter table workspaces
  add goal_unit text not null default '' check (length(goal_unit) <= 40),
  add goal_by date,
  add prefs jsonb not null default '{}' check (length(prefs::text) <= 8000),
  -- Filled in by a hosted edition. Empty on your own server.
  add plan jsonb,
  -- A sample company. Nothing it does ever leaves the server.
  add demo boolean not null default false;

alter table people drop constraint people_role_check;
alter table people
  add constraint people_role_check check (role in ('owner','admin','member')),
  add title text not null default '' check (length(title) <= 80),
  add about text not null default '' check (length(about) <= 300),
  add writing text not null default '' check (length(writing) <= 1000),
  add away text not null default '' check (length(away) <= 40),
  add prefs jsonb not null default '{}' check (length(prefs::text) <= 8000),
  add seen_at timestamptz not null default now();
alter table links drop constraint links_role_check;
alter table links
  add constraint links_role_check check (role in ('owner','admin','member')),
  add created_at timestamptz not null default now();

alter table sessions
  add id uuid not null default gen_random_uuid() unique,
  add device text not null default '',
  add place text not null default '',
  add seen_at timestamptz not null default now();
alter table logins add password_at timestamptz not null default now();

-- People who asked to join a company. They have no account yet.
create table requests (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  email text not null check (length(email) <= 320),
  name text not null default '',
  company text not null check (length(company) <= 80),
  why text not null default '' check (length(why) <= 500),
  created_at timestamptz not null default now(),
  unique (workspace_id, email)
);
alter table requests enable row level security;
alter table requests force row level security;
create policy own_company on requests using (workspace_id = app_ws()) with check (workspace_id = app_ws());

alter table rooms drop constraint rooms_kind_check;
alter table rooms
  add constraint rooms_kind_check check (kind in ('open','private','ask','direct')),
  add agents text[] not null default '{}',
  -- Both people of a direct room, smaller id first, so there is only ever one.
  add pair text;
create unique index one_direct_room on rooms (workspace_id, pair) where pair is not null;

alter table runs drop constraint runs_status_check;
alter table runs
  add constraint runs_status_check check (status in ('queued','working','done','failed','stopped','paused')),
  -- A long task has a title and shows under Agents. A question has none.
  add title text not null default '' check (length(title) <= 200),
  add think text not null default '',
  add cards jsonb not null default '[]',
  add chips jsonb not null default '[]';
-- How often agents found and used a decision.
alter table decisions add uses int not null default 0;

alter table run_steps add sources jsonb not null default '[]';

alter table items
  -- What the change or issue waits for, in words people understand.
  add waits_for text not null default '',
  -- For example "tests passed".
  add checks text not null default '',
  add created_at timestamptz,
  add closed_at timestamptz;

-- One row for each day, so the usage page can draw a chart.
alter table usage rename column month to day;
alter table usage
  add person_id uuid not null default '00000000-0000-0000-0000-000000000000',
  add finished bigint not null default 0,
  -- Thousandths of a penny.
  add cost bigint not null default 0;
alter table usage drop constraint usage_pkey;
alter table usage add primary key (workspace_id, day, agent, model, person_id);

alter table activity add kind text not null default 'people' check (kind in ('people','agents','security')),
  add agent text;

-- One table for every kind of work. crates/store/src/work.rs checks the shape
-- of `data` for each kind before it is saved.
create table work (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  kind text not null check (length(kind) between 1 and 20),
  -- Only this person can see it. Empty means the whole company can.
  owner_id uuid,
  data jsonb not null check (length(data::text) <= 60000),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  foreign key (workspace_id, owner_id) references people (workspace_id, id) on delete cascade
);
create index on work (workspace_id, kind, created_at);
alter table work enable row level security;
alter table work force row level security;
create policy shared_or_mine on work
  using (workspace_id = app_ws() and (owner_id is null or owner_id = app_person()))
  with check (workspace_id = app_ws() and (owner_id is null or owner_id = app_person()));
