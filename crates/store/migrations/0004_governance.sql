-- Who may use which agent for what, a second yes, and a log that stays as written.

alter table actions drop constraint actions_status_check;
alter table actions
  add column agent text,
  add column second_by uuid,
  add column second_print bytea,
  add column second_at timestamptz,
  add constraint actions_status_check
    check (status in ('waiting','asked','approved','sending','sent','failed','unsure','rejected'));
create index on actions (workspace_id, updated_at desc) where status = 'asked';

create function app_is_admin() returns boolean language sql stable as
$$ select exists (select 1 from people where id = app_person() and workspace_id = app_ws()
                  and role in ('owner','admin') and removed_at is null) $$;

-- An owner or admin may read one draft, and only while its writer asks for a
-- second yes. They can never change it.
create policy asked_admins on actions for select
  using (workspace_id = app_ws() and status = 'asked' and app_is_admin());

alter table activity add column outcome text not null default 'done'
  check (outcome in ('done','blocked','failed'));

-- Lines can be added and read, never changed, and removed only after a year.
drop policy own_company on activity;
create policy add_line on activity for insert with check (workspace_id = app_ws());
create policy admins_read on activity for select using (workspace_id = app_ws() and app_is_admin());
create policy old_lines_go on activity for delete
  using (workspace_id = app_ws() and created_at < now() - interval '1 year');
