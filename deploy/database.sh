#!/bin/sh
# Runs once, when the database is first created. Teamspace signs in as this
# plain role, because row security does not apply to a superuser.
set -eu
psql --set=ON_ERROR_STOP=1 --set=password="$TEAMSPACE_DB_PASSWORD" --username "$POSTGRES_USER" <<'SQL'
create role teamspace login password :'password' nosuperuser nobypassrls nocreatedb nocreaterole;
create database teamspace owner teamspace;
SQL
