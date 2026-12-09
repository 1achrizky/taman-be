-- Entitas Task (referensi MN1 Data_Model.md) — dibutuhkan WI-BE-6 untuk counter
-- overview. Endpoint CRUD task milik MN2 (di luar cakupan sprint ini); MN2 boleh
-- memperluas tabel ini lewat migrasi berikutnya.
-- assignee_id: FK -> User.id ditunda sampai model user/Q3 ada (lihat README).

CREATE TABLE task (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES project (id) ON DELETE CASCADE,
    task_number text NOT NULL,
    title varchar(200) NOT NULL,
    status text NOT NULL DEFAULT 'backlog',
    progress integer NOT NULL DEFAULT 0,
    planned_start_date date NOT NULL,
    planned_end_date date NOT NULL,
    assignee_id uuid,
    completed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT task_status_check CHECK (
        status IN ('backlog', 'todo', 'ready', 'in_progress', 'review', 'blocked', 'done')
    ),
    CONSTRAINT task_progress_check CHECK (progress BETWEEN 0 AND 100),
    CONSTRAINT task_dates_check CHECK (planned_end_date >= planned_start_date),
    CONSTRAINT task_number_unique UNIQUE (project_id, task_number)
);

CREATE INDEX task_project_status_idx ON task (project_id, status);
CREATE INDEX task_project_end_date_idx ON task (project_id, planned_end_date);
