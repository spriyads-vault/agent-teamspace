-- Two locks protect every company: the query names the workspace, and
-- PostgreSQL row security checks it again. The server signs in as a role that
-- cannot switch row security off.
--
-- app.workspace and app.person are set at the start of every transaction.

create function app_ws() returns uuid language sql stable as
$$ select nullif(current_setting('app.workspace', true), '')::uuid $$;
create function app_person() returns uuid language sql stable as
$$ select nullif(current_setting('app.person', true), '')::uuid $$;

create table workspaces (
  id uuid primary key,
  name text not null check (length(name) between 1 and 80),
  goal text not null default '',
  goal_done int not null default 0 check (goal_done >= 0),
  goal_target int not null default 0 check (goal_target >= 0),
  monthly_tokens bigint not null default 5000000 check (monthly_tokens >= 0),
  default_agent text not null default 'teamspace',
  created_at timestamptz not null default now()
);

create table people (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null check (length(name) between 1 and 80),
  email text not null,
  role text not null check (role in ('owner','member')),
  face smallint not null default 0,
  created_at timestamptz not null default now(),
  removed_at timestamptz,
  unique (workspace_id, id)
);
create index on people (workspace_id);

-- Sign-in happens before the workspace is known, so these three tables have no
-- row security. Only store/src/accounts.rs reads them. They hold no company data.
create table logins (
  email text primary key,
  person_id uuid not null unique references people on delete cascade,
  workspace_id uuid not null references workspaces on delete cascade,
  password_hash text not null
);
create table sessions (
  token_hash bytea primary key,
  person_id uuid not null references people on delete cascade,
  workspace_id uuid not null references workspaces on delete cascade,
  expires_at timestamptz not null,
  created_at timestamptz not null default now()
);
create index on sessions (person_id);
create table links (
  token_hash bytea primary key,
  kind text not null check (kind in ('invite','reset')),
  workspace_id uuid not null references workspaces on delete cascade,
  person_id uuid references people on delete cascade,
  email text not null,
  role text not null default 'member' check (role in ('owner','member')),
  -- Who made an invite. Their open invites end when they are removed.
  created_by uuid references people on delete cascade,
  expires_at timestamptz not null
);
create index on links (created_by);

create table rooms (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null check (length(name) between 1 and 80),
  kind text not null check (kind in ('open','private','ask')),
  created_by uuid not null,
  created_at timestamptz not null default now(),
  unique (workspace_id, id),
  foreign key (workspace_id, created_by) references people (workspace_id, id)
);
create unique index one_ask_room on rooms (created_by) where kind = 'ask';
create table room_members (
  workspace_id uuid not null,
  room_id uuid not null,
  person_id uuid not null,
  read_seq bigint not null default 0,
  primary key (room_id, person_id),
  foreign key (workspace_id, room_id) references rooms (workspace_id, id) on delete cascade,
  foreign key (workspace_id, person_id) references people (workspace_id, id) on delete cascade
);
create index on room_members (person_id);

create table runs (
  id uuid primary key,
  workspace_id uuid not null,
  room_id uuid not null,
  asked_by uuid not null,
  agent text not null,
  job text not null,
  model text not null default '',
  status text not null check (status in ('queued','working','done','failed','stopped')),
  question text not null,
  answer text not null default '',
  error text not null default '',
  read_outside boolean not null default false,
  input_tokens bigint not null default 0,
  output_tokens bigint not null default 0,
  created_at timestamptz not null default now(),
  finished_at timestamptz,
  unique (workspace_id, id),
  foreign key (workspace_id, room_id) references rooms (workspace_id, id) on delete cascade,
  foreign key (workspace_id, asked_by) references people (workspace_id, id)
);
create index on runs (workspace_id, created_at desc);
create table run_steps (
  id bigint generated always as identity primary key,
  workspace_id uuid not null,
  run_id uuid not null,
  title text not null,
  detail text not null default '',
  created_at timestamptz not null default now(),
  foreign key (workspace_id, run_id) references runs (workspace_id, id) on delete cascade
);
create index on run_steps (run_id, id);

create table messages (
  id uuid primary key,
  seq bigint generated always as identity,
  workspace_id uuid not null,
  room_id uuid not null,
  person_id uuid,
  agent text,
  run_id uuid,
  body text not null check (length(body) between 1 and 40000),
  created_at timestamptz not null default now(),
  check ((person_id is null) <> (agent is null)),
  foreign key (workspace_id, room_id) references rooms (workspace_id, id) on delete cascade,
  foreign key (workspace_id, person_id) references people (workspace_id, id),
  foreign key (workspace_id, run_id) references runs (workspace_id, id)
);
create index on messages (room_id, seq);

-- PostgreSQL does not use a word index on a table with row security, so a
-- large company would wait seconds for a search. This table finds candidates
-- quickly. It has no row security, and the search only takes ids from it:
-- what a person may see is still decided by the policies on messages.
create table message_words (
  message_id uuid primary key references messages on delete cascade,
  workspace_id uuid not null,
  seq bigint not null,
  words tsvector not null
);
create index on message_words using gin (words);
create function keep_words() returns trigger language plpgsql as $$
begin
  insert into message_words values (new.id, new.workspace_id, new.seq, to_tsvector('english', left(new.body, 20000)));
  return null;
end $$;
create trigger keep_words after insert on messages for each row execute function keep_words();

create table docs (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  title text not null check (length(title) between 1 and 200),
  kind text not null default 'page' check (kind in ('page','agreement')),
  body text not null default '' check (length(body) <= 200000),
  version int not null default 1,
  private_to uuid,
  updated_by text not null,
  -- Written by an agent that had read outside text. Cleared when a person
  -- saves or shares the page, because then a person has checked it.
  read_outside boolean not null default false,
  updated_at timestamptz not null default now(),
  words tsvector generated always as (to_tsvector('english', title || ' ' || left(body, 100000))) stored,
  unique (workspace_id, id),
  foreign key (workspace_id, private_to) references people (workspace_id, id) on delete cascade
);
create index on docs (workspace_id, updated_at desc);
create index on docs using gin (words);
create table doc_versions (
  workspace_id uuid not null,
  doc_id uuid not null,
  version int not null,
  title text not null,
  body text not null,
  updated_by text not null,
  created_at timestamptz not null default now(),
  primary key (doc_id, version),
  foreign key (workspace_id, doc_id) references docs (workspace_id, id) on delete cascade
);

create table decisions (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  body text not null check (length(body) between 1 and 500),
  why text not null default '' check (length(why) <= 500),
  -- Suggested by an agent that had read outside text.
  read_outside boolean not null default false,
  status text not null check (status in ('suggested','saved')),
  -- A suggestion from a private room must stay with the person who asked.
  private_to uuid,
  decided_by text not null,
  created_at timestamptz not null default now(),
  words tsvector generated always as (to_tsvector('english', body || ' ' || why)) stored,
  foreign key (workspace_id, private_to) references people (workspace_id, id) on delete cascade
);
create index on decisions (workspace_id, created_at desc);

create table actions (
  id uuid primary key,
  workspace_id uuid not null,
  owner_id uuid not null,
  run_id uuid,
  kind text not null,
  target text not null check (length(target) between 1 and 320),
  subject text not null check (length(subject) <= 500),
  body text not null check (length(body) <= 100000),
  status text not null default 'waiting'
    check (status in ('waiting','approved','sending','sent','failed','unsure','rejected')),
  approved_by uuid,
  approved_print bytea,
  approved_at timestamptz,
  result text not null default '',
  check_note text not null default '',
  read_outside boolean not null default false,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  foreign key (workspace_id, owner_id) references people (workspace_id, id) on delete cascade,
  foreign key (workspace_id, run_id) references runs (workspace_id, id)
);
create index on actions (owner_id, updated_at desc);

create table items (
  workspace_id uuid not null references workspaces on delete cascade,
  source text not null check (source in ('github','gitlab')),
  repo text not null,
  number bigint not null,
  kind text not null check (kind in ('issue','change')),
  title text not null,
  body text not null default '',
  state text not null,
  author text not null default '',
  url text not null default '',
  updated_at timestamptz not null,
  words tsvector generated always as (to_tsvector('english', title || ' ' || left(body, 50000))) stored,
  primary key (workspace_id, source, repo, kind, number)
);
create index on items using gin (words);

create table connections (
  workspace_id uuid not null references workspaces on delete cascade,
  kind text not null check (kind in ('anthropic','openai','xai','custom','github','gitlab','email')),
  settings jsonb not null,
  secret bytea not null,
  updated_at timestamptz not null default now(),
  primary key (workspace_id, kind)
);

create table usage (
  workspace_id uuid not null references workspaces on delete cascade,
  month date not null,
  agent text not null,
  model text not null,
  runs bigint not null default 0,
  tokens bigint not null default 0,
  primary key (workspace_id, month, agent, model)
);

create table activity (
  id bigint generated always as identity primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  person_id uuid,
  what text not null,
  created_at timestamptz not null default now()
);
create index on activity (workspace_id, id desc);

-- Work for the background workers. Holds only ids, so it needs no row security.
create table jobs (
  id uuid primary key,
  workspace_id uuid not null references workspaces on delete cascade,
  person_id uuid not null,
  kind text not null check (kind in ('run','send','check')),
  ref_id uuid not null,
  attempts int not null default 0,
  run_at timestamptz not null default now(),
  -- A job is deleted when it ends, so the same work can never be queued twice.
  unique (kind, ref_id)
);
create index on jobs (run_at);

do $$
declare t text;
begin
  foreach t in array array['workspaces','people','rooms','room_members','runs','run_steps','messages',
    'docs','doc_versions','decisions','actions','items','connections','activity','usage'] loop
    execute format('alter table %I enable row level security', t);
    execute format('alter table %I force row level security', t);
  end loop;
  foreach t in array array['people','room_members','items','connections','activity','usage'] loop
    execute format('create policy own_company on %I using (workspace_id = app_ws()) with check (workspace_id = app_ws())', t);
  end loop;
end $$;

create policy own_company on workspaces using (id = app_ws()) with check (id = app_ws());
create policy can_see on rooms
  using (workspace_id = app_ws() and (kind = 'open' or exists
    (select 1 from room_members m where m.room_id = rooms.id and m.person_id = app_person())))
  with check (workspace_id = app_ws() and created_by = app_person());
create policy in_my_rooms on messages
  using (workspace_id = app_ws() and exists (select 1 from rooms r where r.id = messages.room_id))
  with check (workspace_id = app_ws() and exists (select 1 from rooms r where r.id = messages.room_id));
create policy in_my_rooms on runs
  using (workspace_id = app_ws() and exists (select 1 from rooms r where r.id = runs.room_id))
  with check (workspace_id = app_ws() and exists (select 1 from rooms r where r.id = runs.room_id));
create policy in_my_rooms on run_steps
  using (workspace_id = app_ws() and exists (select 1 from runs r where r.id = run_steps.run_id))
  with check (workspace_id = app_ws());
create policy shared_or_mine on docs
  using (workspace_id = app_ws() and (private_to is null or private_to = app_person()))
  with check (workspace_id = app_ws() and (private_to is null or private_to = app_person()));
create policy shared_or_mine on doc_versions
  using (workspace_id = app_ws() and exists (select 1 from docs d where d.id = doc_versions.doc_id))
  with check (workspace_id = app_ws());
create policy shared_or_mine on decisions
  using (workspace_id = app_ws() and (private_to is null or private_to = app_person()))
  with check (workspace_id = app_ws() and (private_to is null or private_to = app_person()));
create policy only_mine on actions
  using (workspace_id = app_ws() and owner_id = app_person())
  with check (workspace_id = app_ws() and owner_id = app_person());
