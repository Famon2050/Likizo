create table if not exists public.approve_orgs (id text primary key, data jsonb not null);
create table if not exists public.approve_people (id text primary key, data jsonb not null, code text, code_until timestamptz);
create table if not exists public.approve_requests (id text primary key, org text not null, ref text not null, token text not null, step int not null, status text not null, data jsonb not null, at timestamptz not null default now(), created timestamptz not null default now());
create index if not exists approve_requests_token on public.approve_requests (token);
create index if not exists approve_requests_org on public.approve_requests (org, ref);
create table if not exists public.approve_hits (key text primary key, n int not null, since timestamptz not null);
alter table public.approve_orgs enable row level security;
alter table public.approve_people enable row level security;
alter table public.approve_requests enable row level security;
alter table public.approve_hits enable row level security;

create or replace function public.approve_hit(p_key text, p_limit int, p_seconds int) returns boolean
language sql security invoker set search_path = '' as $$
  insert into public.approve_hits as h (key, n, since) values (p_key, 1, now())
  on conflict (key) do update set
    n = case when h.since < now() - make_interval(secs => p_seconds) then 1 else h.n + 1 end,
    since = case when h.since < now() - make_interval(secs => p_seconds) then now() else h.since end
  returning n <= p_limit;
$$;
revoke execute on function public.approve_hit(text, int, int) from public, anon, authenticated;
grant execute on function public.approve_hit(text, int, int) to service_role;
