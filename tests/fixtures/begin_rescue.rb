begin
  do_something
rescue  ArgumentError  =>  e
  puts  e.message
rescue  StandardError,  RuntimeError
  puts  "error"
else
  puts  "success"
ensure
  cleanup
end
