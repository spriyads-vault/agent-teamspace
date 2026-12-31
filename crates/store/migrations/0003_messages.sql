-- Threads, edits, mentions and notices, and one mailbox for each person.

alter table messages
  -- The message this one answers. Threads are one level deep.
  add parent_id uuid references messages on delete cascade,
  add edited_at timestamptz,
  -- Set when a message with answers under it is deleted. Its words are gone.
  add deleted_at timestamptz,
  add mentions uuid[] not null default '{}';
alter table messages drop constraint messages_body_check;
alter table messages add constraint messages_body_check
  check (length(body) between 1 and 40000 or (body = '' and deleted_at is not null));
create index on messages (parent_id) where parent_id is not null;
alter table runs
  add thread_id uuid references messages on delete set null,
  -- The message that asked, so its words go when the message goes.
  add message_id uuid references messages on delete set null;

-- What a person wants to hear about a room: every message, only what calls
-- them, or nothing.
alter table room_members add notify text not null default 'mentions' check (notify in ('all','mentions','mute'));
-- Every connected agent may work in a new room, until someone says otherwise.
alter table rooms alter agents set default '{claude,chatgpt,grok,local}';
update rooms set agents = default where agents = '{}';

-- When a message changes, search finds the new words.
create function change_words() returns trigger language plpgsql as $$
begin
  update message_words set words = to_tsvector('english', left(new.body, 20000)) where message_id = new.id;
  return null;
end $$;
create trigger change_words after update of body on messages for each row execute function change_words();

-- Something a person should know. Only that person can see it.
create table notices (
  id uuid primary key,
  workspace_id uuid not null,
  person_id uuid not null,
  -- mention, message, approval, review or conflict.
  kind text not null check (kind in ('mention','message','approval','review','conflict')),
  title text not null check (length(title) <= 200),
  body text not null default '' check (length(body) <= 300),
  -- The message it is about. Its words are read from there, so an edit or a
  -- delete changes the notice too.
  about uuid references messages on delete cascade,
  -- Where it opens, such as room/<id>/<thread> or emails/<id>.
  link text not null default '',
  created_at timestamptz not null default now(),
  read_at timestamptz,
  foreign key (workspace_id, person_id) references people (workspace_id, id) on delete cascade
);
create index on notices (person_id, created_at desc);
alter table notices enable row level security;
alter table notices force row level security;
create policy only_mine on notices for select using (workspace_id = app_ws() and person_id = app_person());
create policy mark_mine on notices for update using (workspace_id = app_ws() and person_id = app_person())
  with check (workspace_id = app_ws() and person_id = app_person());
-- One person's message makes a notice for another, so adding is open to the company.
create policy tell_others on notices for insert with check (workspace_id = app_ws());

-- A Gmail connection belongs to one person: its kind is gmail:<person id>.
alter table connections drop constraint connections_kind_check;
alter table connections add constraint connections_kind_check
  check (kind in ('anthropic','openai','xai','custom','github','gitlab','email') or kind ~ '^gmail:[0-9a-f-]{36}$');
alter table jobs drop constraint jobs_kind_check;
alter table jobs add constraint jobs_kind_check check (kind in ('run','send','check','mail'));

alter table usage add cached bigint not null default 0;

-- One email becomes one record, however often it is read.
alter table work add source text;
create unique index on work (owner_id, source) where source is not null;

-- Set while a worker has the job, so that one company cannot take them all.
alter table jobs add held_until timestamptz;
create index on jobs (workspace_id, held_until) where held_until is not null;

-- A shared page shows only what was written since it was shared.
alter table docs add first_version int not null default 1;
drop policy shared_or_mine on doc_versions;
create policy shared_or_mine on doc_versions
  using (workspace_id = app_ws() and exists (select 1 from docs d where d.id = doc_versions.doc_id
    and doc_versions.version >= d.first_version))
  with check (workspace_id = app_ws());

-- Owners and admins who can see a room may change it, not only its maker.
drop policy can_see on rooms;
create policy can_see on rooms for select
  using (workspace_id = app_ws() and (kind = 'open' or exists
    (select 1 from room_members m where m.room_id = rooms.id and m.person_id = app_person())));
create policy make_own on rooms for insert with check (workspace_id = app_ws() and created_by = app_person());
create policy manage on rooms for update
  using (workspace_id = app_ws() and (created_by = app_person() or exists
    (select 1 from people p where p.id = app_person() and p.role in ('owner','admin'))))
  with check (workspace_id = app_ws());

-- Deleting a company deletes everything in it, whatever points at what.
alter table rooms drop constraint rooms_workspace_id_created_by_fkey,
  add foreign key (workspace_id, created_by) references people (workspace_id, id) on delete cascade;
alter table runs drop constraint runs_workspace_id_asked_by_fkey,
  add foreign key (workspace_id, asked_by) references people (workspace_id, id) on delete cascade;
alter table messages drop constraint messages_workspace_id_person_id_fkey,
  add foreign key (workspace_id, person_id) references people (workspace_id, id) on delete cascade,
  drop constraint messages_workspace_id_run_id_fkey,
  add foreign key (workspace_id, run_id) references runs (workspace_id, id) on delete cascade;
alter table actions drop constraint actions_workspace_id_run_id_fkey,
  add foreign key (workspace_id, run_id) references runs (workspace_id, id) on delete cascade;
-- Without these, each deleted message would read whole tables.
create index on messages (run_id) where run_id is not null;
create index on actions (run_id) where run_id is not null;
create index on runs (thread_id) where thread_id is not null;
create index on runs (message_id) where message_id is not null;
create index on runs (asked_by);
create index on messages (person_id);
create index on notices (about) where about is not null;
