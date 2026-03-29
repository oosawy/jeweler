x  =  <<~HEREDOC
  hello
  world
HEREDOC

y  =  <<~SQL
  SELECT *
  FROM users
  WHERE active = true
SQL

z = "not a heredoc"
