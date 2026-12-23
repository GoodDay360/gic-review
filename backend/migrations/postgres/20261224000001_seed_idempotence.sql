-- Seed defaults without tripping on unique indexes that may already exist from earlier
-- incremental migrations (for example lower(slug) or lower(name) unique indexes).

INSERT INTO video_languages (id, name)
SELECT v.id, v.name
FROM (VALUES (1::bigint, 'English'), (2::bigint, 'Khmer')) AS v(id, name)
WHERE NOT EXISTS (
    SELECT 1 FROM video_languages l WHERE l.id = v.id OR lower(l.name) = lower(v.name)
);
SELECT setval(
    pg_get_serial_sequence('video_languages', 'id'),
    GREATEST((SELECT COALESCE(MAX(id), 1) FROM video_languages), 1)
);

INSERT INTO categories (slug, name, description, sort_order)
SELECT 'general', 'General', 'Rename this category (e.g. I4) in the admin dashboard.', 0
WHERE NOT EXISTS (SELECT 1 FROM categories WHERE lower(slug) = 'general');

INSERT INTO subjects (category_id, slug, name, description, color, sort_order)
SELECT c.id, 'hci', 'Human Computer Interaction',
       'Usability, user-centred design, interaction principles and evaluation methods.',
       'mauve', 0
FROM categories c
WHERE lower(c.slug) = 'general'
  AND NOT EXISTS (
      SELECT 1 FROM subjects s WHERE s.category_id = c.id AND lower(s.slug) = 'hci'
  );
