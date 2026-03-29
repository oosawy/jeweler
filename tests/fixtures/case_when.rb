case   status
when  :active
  puts  "active"
when :inactive,   :archived
  puts "not active"
else
  puts "unknown"
end

case
when x  >  0
  "positive"
when x  <  0
  "negative"
else
  "zero"
end

result = case  direction
         when :north
           go_north
         when :south
           go_south
         end
