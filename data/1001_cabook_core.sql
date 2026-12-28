-- 1001_cabook_core.sql. Migrasi produk (rentang 1000+). Waktu = Unix milidetik.
-- Kolom sinkron wajib CAFramework ada di setiap tabel data pengguna.

CREATE TABLE books (
  id TEXT PRIMARY KEY,
  edition_key TEXT NOT NULL,
  edition_version TEXT NOT NULL,
  title TEXT NOT NULL,
  settings_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);

CREATE TABLE people (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id),
  name TEXT NOT NULL,
  role TEXT NOT NULL,
  sort INTEGER NOT NULL DEFAULT 0,
  hidden INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);

-- Item tambahan pengguna (item_key = 'u-<ulid>') atau penyesuaian item bawaan (item_key = kunci paket).
CREATE TABLE custom_items (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id),
  list_key TEXT NOT NULL,
  item_key TEXT NOT NULL,
  label TEXT,
  points INTEGER,
  sort INTEGER,
  hidden INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);
CREATE UNIQUE INDEX ux_custom_items ON custom_items(book_id, list_key, item_key) WHERE deleted_at IS NULL;

CREATE TABLE custom_fields (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id),
  block_ref TEXT NOT NULL,
  field_key TEXT NOT NULL,
  label TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('check','number','text')),
  sort INTEGER NOT NULL DEFAULT 0,
  hidden INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);
CREATE UNIQUE INDEX ux_custom_fields ON custom_fields(book_id, block_ref, field_key) WHERE deleted_at IS NULL;

-- Satu baris per sel. person_id dan item_key kosong ('') bila tidak dipakai, bukan NULL, agar indeks unik bekerja.
CREATE TABLE entries (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id),
  block_ref TEXT NOT NULL,
  period_key TEXT NOT NULL,
  person_id TEXT NOT NULL DEFAULT '',
  item_key TEXT NOT NULL DEFAULT '',
  field_key TEXT NOT NULL,
  value_text TEXT,
  value_num TEXT,                 -- desimal sebagai teks; tidak pernah REAL
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private')),
  CHECK (value_text IS NOT NULL OR value_num IS NOT NULL OR deleted_at IS NOT NULL)
);
CREATE UNIQUE INDEX ux_entries ON entries(book_id, block_ref, period_key, person_id, item_key, field_key) WHERE deleted_at IS NULL;
CREATE INDEX ix_entries_read ON entries(book_id, block_ref, field_key, item_key, period_key) WHERE deleted_at IS NULL;

CREATE TABLE records (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id),
  block_ref TEXT NOT NULL,
  period_key TEXT NOT NULL,
  person_id TEXT NOT NULL DEFAULT '',
  sort INTEGER NOT NULL DEFAULT 0,
  data_json TEXT NOT NULL CHECK (json_valid(data_json)),
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);
CREATE INDEX ix_records_read ON records(book_id, block_ref, period_key) WHERE deleted_at IS NULL;

CREATE TABLE hijri_overrides (
  id TEXT PRIMARY KEY,
  hijri_year INTEGER NOT NULL,
  hijri_month INTEGER NOT NULL CHECK (hijri_month BETWEEN 1 AND 12),
  start_date TEXT NOT NULL,       -- YYYY-MM-DD
  confirmed INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);
CREATE UNIQUE INDEX ux_hijri ON hijri_overrides(hijri_year, hijri_month) WHERE deleted_at IS NULL;

CREATE TABLE documents (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  size_bytes INTEGER NOT NULL,
  page_count INTEGER,
  last_page INTEGER NOT NULL DEFAULT 1,
  view_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);
CREATE UNIQUE INDEX ux_documents ON documents(sha256) WHERE deleted_at IS NULL;

CREATE TABLE document_notes (
  id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES documents(id),
  kind TEXT NOT NULL CHECK (kind IN ('bookmark','highlight','note')),
  page INTEGER NOT NULL CHECK (page >= 1),
  color TEXT,
  quote TEXT,
  anchor_json TEXT,               -- persegi dalam koordinat PDF, bukan piksel layar
  body TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);
CREATE INDEX ix_document_notes ON document_notes(document_id, page) WHERE deleted_at IS NULL;

CREATE TABLE ai_memories (
  id TEXT PRIMARY KEY,
  scope TEXT NOT NULL,            -- 'app' atau id buku
  content TEXT NOT NULL CHECK (length(content) <= 500),
  source TEXT NOT NULL CHECK (source IN ('user','ai_confirmed')),
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, deleted_at INTEGER,
  rev INTEGER NOT NULL DEFAULT 1, origin_device_id TEXT NOT NULL,
  owner_profile_id TEXT NOT NULL,
  visibility TEXT NOT NULL CHECK (visibility IN ('shared','private_summary','private'))
);

-- Tabel lokal, dikecualikan dari konvensi sinkron. Alasan ditulis di daftar pengecualian tes.
CREATE TABLE ai_actions (
  id TEXT PRIMARY KEY,
  intent TEXT NOT NULL,
  payload_json TEXT NOT NULL CHECK (json_valid(payload_json)),
  before_json TEXT,
  status TEXT NOT NULL CHECK (status IN ('proposed','applied','rejected','undone','expired')),
  origin TEXT NOT NULL CHECK (origin IN ('local','ai')),
  created_at INTEGER NOT NULL, decided_at INTEGER
);
CREATE TABLE license_tokens (
  license_key TEXT PRIMARY KEY,
  payload TEXT NOT NULL, signature TEXT NOT NULL, key_version INTEGER NOT NULL,
  verified_at INTEGER NOT NULL
);
CREATE TABLE license_clock (id INTEGER PRIMARY KEY CHECK (id = 1), last_seen INTEGER NOT NULL);
CREATE TABLE edition_packs (
  edition_key TEXT NOT NULL, version TEXT NOT NULL, sha256 TEXT NOT NULL, installed_at INTEGER NOT NULL,
  PRIMARY KEY (edition_key, version)
);

CREATE INDEX ix_books_owner ON books(owner_profile_id, visibility);
CREATE INDEX ix_people_book ON people(book_id, sort) WHERE deleted_at IS NULL;
CREATE INDEX ix_books_upd ON books(updated_at);
CREATE INDEX ix_entries_upd ON entries(updated_at);
CREATE INDEX ix_records_upd ON records(updated_at);
