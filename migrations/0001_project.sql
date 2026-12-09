-- MN1 Sprint 1: entitas Project (Data_Model.md).
-- created_by: FK -> User.id ditunda sampai model user/Q3 ada (lihat README keputusan Q3).

CREATE TABLE project (
    id uuid PRIMARY KEY,
    name varchar(120) NOT NULL,
    description text,
    start_date date NOT NULL,
    deadline date NOT NULL,
    status text NOT NULL DEFAULT 'active',
    created_by uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT project_deadline_check CHECK (deadline >= start_date),
    CONSTRAINT project_status_check CHECK (status IN ('active', 'archived'))
);

CREATE INDEX project_created_at_idx ON project (created_at DESC);
