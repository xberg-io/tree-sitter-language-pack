CREATE TABLE dbo.users (
--               ^ definition.class
  id int NOT NULL,
--^ definition.field
  team int REFERENCES dbo.teams (id)
--                        ^ reference.class
)
GO
CREATE VIEW dbo.active_users AS SELECT id FROM dbo.users
--              ^ definition.class
GO
CREATE PROCEDURE [dbo].[touch_user] @id int AS UPDATE users SET seen = 1
--                      ^ definition.function
GO
CREATE FUNCTION add_one(@x int) RETURNS int AS BEGIN RETURN @x + 1 END
--              ^ definition.function
GO
CREATE OR ALTER PROC refresh AS SELECT 1
--                   ^ definition.function
