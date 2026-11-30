-- Q3 : schéma Supabase.
-- À exécuter une fois dans « SQL Editor » (Supabase), d'un seul bloc. Ré-exécutable.

-- ---------------------------------------------------------------------------
-- Pilotes
-- ---------------------------------------------------------------------------
create table if not exists public.profiles (
  id          uuid primary key references auth.users (id) on delete cascade,
  pseudo      text not null unique check (char_length(pseudo) between 2 and 24),
  created_at  timestamptz not null default now()
);

drop table if exists public.app_config;

-- À la création d'un compte (depuis l'appli) : crée le profil avec le pseudo choisi
-- (suffixe ajouté s'il est déjà pris).
create or replace function public.handle_new_user() returns trigger
language plpgsql security definer set search_path = public as $$
declare
  wanted   text;
  candidate text;
  n int := 1;
begin
  wanted := left(coalesce(nullif(trim(new.raw_user_meta_data ->> 'pseudo'), ''), split_part(new.email, '@', 1)), 20);
  if char_length(wanted) < 2 then wanted := 'Pilote'; end if;
  candidate := wanted;
  while exists (select 1 from public.profiles where pseudo = candidate) loop
    n := n + 1;
    candidate := wanted || ' ' || n;
  end loop;
  insert into public.profiles (id, pseudo) values (new.id, candidate) on conflict (id) do nothing;
  return new;
end $$;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created after insert on auth.users
  for each row execute function public.handle_new_user();

-- Comptes créés avant le déclencheur.
insert into public.profiles (id, pseudo)
select id, split_part(email, '@', 1) from auth.users
on conflict (id) do nothing;

-- ---------------------------------------------------------------------------
-- Championnats et manches
-- ---------------------------------------------------------------------------
create table if not exists public.championships (
  id          uuid primary key default gen_random_uuid(),
  name        text not null,
  -- Points par position : points[1] au vainqueur de la manche, points[2] au second.
  -- Les classements sont calculés par l'appli à partir des tours (une seule règle de
  -- calcul, la même en ligne et en démonstration).
  points      int[] not null default '{25,18}',
  created_by  uuid not null default auth.uid() references public.profiles (id),
  created_at  timestamptz not null default now()
);

-- Événements : le cœur de Q3. Un événement fixe le circuit, la ou les voitures, les
-- conditions (heure, météo, adhérence, aides, usure, consommation, dégâts…) et la fenêtre
-- pendant laquelle les chronos comptent. Plusieurs événements peuvent se dérouler en même
-- temps.
create table if not exists public.events (
  id               uuid primary key default gen_random_uuid(),
  championship_id  uuid references public.championships (id) on delete set null,
  name             text not null,
  notes            text not null default '',
  -- Circuit : { id, layout, name, author, version, url, official, length }
  track            jsonb not null,
  -- Voitures autorisées : [{ id, name, brand, author, version, url, official }]
  cars             jsonb not null check (jsonb_typeof(cars) = 'array' and jsonb_array_length(cars) > 0),
  starts_at        timestamptz not null,
  ends_at          timestamptz not null,
  conditions       jsonb not null default '{}',
  created_by       uuid not null default auth.uid() references public.profiles (id),
  created_at       timestamptz not null default now(),
  check (ends_at > starts_at)
);

create index if not exists events_window_idx on public.events (starts_at, ends_at);

-- ---------------------------------------------------------------------------
-- Setups publiés
-- ---------------------------------------------------------------------------
create table if not exists public.setups (
  id            uuid primary key default gen_random_uuid(),
  owner_id      uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  car           text not null,
  track         text not null,
  name          text not null,
  notes         text not null default '',
  hash          text not null,
  storage_path  text not null,
  created_at    timestamptz not null default now(),
  unique (owner_id, hash)
);

-- ---------------------------------------------------------------------------
-- Tours (envoyés automatiquement par l'appli, jamais saisis à la main)
-- ---------------------------------------------------------------------------
create table if not exists public.laps (
  id              uuid primary key,
  driver_id       uuid not null default auth.uid() references public.profiles (id) on delete cascade,
  car             text not null,
  track           text not null,
  layout          text not null default '',
  lap_number      int not null,
  lap_time_ms     int not null check (lap_time_ms > 0),
  sectors_ms      int[] not null default '{}',
  valid           boolean not null,
  invalid_reason  text,
  kind            text not null check (kind in ('flying', 'out', 'in', 'incomplete')),
  recorded_at     timestamptz not null,
  track_length_m  real,
  air_temp        real,
  road_temp       real,
  grip            real,
  setup_name      text,
  setup_hash      text,
  setup_inferred  boolean not null default true,
  has_telemetry   boolean not null default false,
  telemetry_path  text,
  source          text not null default 'assetto-corsa',
  app_version     text,
  -- Événement lancé par Quick Play pendant lequel le tour a été roulé (sinon rattachement
  -- par voiture, circuit et fenêtre de temps).
  event_id        uuid references public.events (id) on delete set null,
  -- Session de roulage (une sortie en piste), pour regrouper les chronos.
  session_id      uuid,
  -- Conditions relevées dans le jeu pendant le tour (aides, usure, consommation, dégâts,
  -- températures) : comparées aux règles de l'événement.
  conditions      jsonb not null default '{}',
  created_at      timestamptz not null default now()
);

alter table public.laps add column if not exists event_id uuid references public.events (id) on delete set null;
alter table public.laps add column if not exists conditions jsonb not null default '{}';
alter table public.laps add column if not exists session_id uuid;

create index if not exists laps_combo_idx on public.laps (car, track, layout, recorded_at);
create index if not exists laps_driver_idx on public.laps (driver_id, recorded_at desc);
create index if not exists laps_event_idx on public.laps (event_id);

-- ---------------------------------------------------------------------------
-- Sécurité : tout le monde (connecté) lit tout ; chacun n'écrit que ses données
-- ---------------------------------------------------------------------------
alter table public.profiles      enable row level security;
alter table public.championships enable row level security;
alter table public.events        enable row level security;
alter table public.setups        enable row level security;
alter table public.laps          enable row level security;

do $$
declare t text;
begin
  foreach t in array array['profiles', 'championships', 'events', 'setups', 'laps'] loop
    execute format('drop policy if exists "lecture" on public.%I', t);
    execute format('create policy "lecture" on public.%I for select to authenticated using (true)', t);
  end loop;
end $$;

drop policy if exists "profil perso" on public.profiles;
create policy "profil perso" on public.profiles for update to authenticated
  using (id = auth.uid()) with check (id = auth.uid());

drop policy if exists "tours perso" on public.laps;
create policy "tours perso" on public.laps for insert to authenticated with check (driver_id = auth.uid());
drop policy if exists "tours perso suppr" on public.laps;
create policy "tours perso suppr" on public.laps for delete to authenticated using (driver_id = auth.uid());

drop policy if exists "setups perso" on public.setups;
create policy "setups perso" on public.setups for all to authenticated
  using (owner_id = auth.uid()) with check (owner_id = auth.uid());

-- Tout pilote crée des événements et championnats ; seul leur créateur les modifie ou les supprime.
drop policy if exists "gestion" on public.events;
drop policy if exists "creation" on public.events;
drop policy if exists "createur" on public.events;
drop policy if exists "createur suppr" on public.events;
create policy "creation" on public.events for insert to authenticated with check (created_by = auth.uid());
create policy "createur" on public.events for update to authenticated using (created_by = auth.uid()) with check (created_by = auth.uid());
create policy "createur suppr" on public.events for delete to authenticated using (created_by = auth.uid());
drop policy if exists "gestion" on public.championships;
drop policy if exists "creation" on public.championships;
drop policy if exists "createur" on public.championships;
drop policy if exists "createur suppr" on public.championships;
create policy "creation" on public.championships for insert to authenticated with check (created_by = auth.uid());
create policy "createur" on public.championships for update to authenticated using (created_by = auth.uid()) with check (created_by = auth.uid());
create policy "createur suppr" on public.championships for delete to authenticated using (created_by = auth.uid());

-- ---------------------------------------------------------------------------
-- Fichiers : télémétrie compressée et setups, rangés par pilote
-- ---------------------------------------------------------------------------
insert into storage.buckets (id, name, public, file_size_limit)
values ('telemetry', 'telemetry', false, 5242880), ('setups', 'setups', false, 1048576)
on conflict (id) do nothing;

drop policy if exists "q3 lecture" on storage.objects;
create policy "q3 lecture" on storage.objects for select to authenticated
  using (bucket_id in ('telemetry', 'setups'));
drop policy if exists "q3 ecriture" on storage.objects;
create policy "q3 ecriture" on storage.objects for insert to authenticated
  with check (bucket_id in ('telemetry', 'setups') and (storage.foldername(name))[1] = auth.uid()::text);
-- Le remplacement d'un fichier (envoi répété) passe par une mise à jour.
drop policy if exists "q3 remplacement" on storage.objects;
create policy "q3 remplacement" on storage.objects for update to authenticated
  using (bucket_id in ('telemetry', 'setups') and (storage.foldername(name))[1] = auth.uid()::text)
  with check (bucket_id in ('telemetry', 'setups') and (storage.foldername(name))[1] = auth.uid()::text);
drop policy if exists "q3 suppression" on storage.objects;
create policy "q3 suppression" on storage.objects for delete to authenticated
  using (bucket_id in ('telemetry', 'setups') and (storage.foldername(name))[1] = auth.uid()::text);

-- ---------------------------------------------------------------------------
-- Mises à jour instantanées dans l'appli
-- ---------------------------------------------------------------------------
do $$
declare t text;
begin
  foreach t in array array['laps', 'setups', 'events', 'championships', 'profiles'] loop
    if not exists (
      select 1 from pg_publication_tables
      where pubname = 'supabase_realtime' and schemaname = 'public' and tablename = t
    ) then
      execute format('alter publication supabase_realtime add table public.%I', t);
    end if;
  end loop;
end $$;

-- ---------------------------------------------------------------------------
-- Maintien en activité : appelé tous les 3 jours par GitHub Actions (offre gratuite :
-- un projet sans activité pendant 7 jours est mis en pause)
-- ---------------------------------------------------------------------------
create table if not exists public.keepalive (
  id        int primary key default 1 check (id = 1),
  pinged_at timestamptz not null default now()
);
alter table public.keepalive enable row level security;

create or replace function public.ping() returns timestamptz
language sql security definer set search_path = public as $$
  insert into public.keepalive (id, pinged_at) values (1, now())
  on conflict (id) do update set pinged_at = excluded.pinged_at
  returning pinged_at;
$$;
revoke all on function public.ping() from public;
grant execute on function public.ping() to anon, authenticated;
