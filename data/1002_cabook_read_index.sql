-- A page loads every cell of its blocks. With all loaded columns in the index, SQLite reads it in
-- order instead of fetching each row from a random (encrypted) table page.
CREATE INDEX ix_entries_page ON entries(book_id, block_ref, period_key, person_id, item_key, field_key, value_text, value_num, updated_at) WHERE deleted_at IS NULL;
DROP INDEX ix_entries_read;
