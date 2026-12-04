CREATE TABLE IF NOT EXISTS start_photos (
    id           BIGSERIAL PRIMARY KEY,
    upcoming_id  BIGINT NOT NULL REFERENCES upcoming_events(id) ON DELETE CASCADE,
    is_cover     BOOLEAN NOT NULL DEFAULT FALSE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS start_photos_one_cover
    ON start_photos (upcoming_id)
    WHERE is_cover;

CREATE INDEX IF NOT EXISTS start_photos_upcoming
    ON start_photos (upcoming_id, id);
