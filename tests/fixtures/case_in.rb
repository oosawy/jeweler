case  [1,  2,  3]
in  [Integer  =>  a, Integer  =>  b,  *]
  puts  "matched: #{a}, #{b}"
in  {name: String  =>  name}
  puts  name
else
  puts  "no match"
end
