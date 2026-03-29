foo.bar.baz

items.select { |i| i.active? }.map { |i| i.name }.sort.uniq

result = users.where(active: true).order(:name).limit(10).map { |u| u.email }

a.b

very_long_variable_name.first_method_call(arg1, arg2).second_method_call(arg3, arg4).third_method_call(arg5, arg6).fourth_method_call(arg7, arg8)

obj&.method_name
