class Calculator  <  Base
  def add( a,b )
      a+b
  end

  def subtract(a,    b)
        a -   b
  end

  def compute( x,y, op )
      if op==:add
            result = add( x,y )
      elsif op == :sub
        result=subtract(x ,  y)
      else
              result = nil
      end
      result
  end
end

calc=Calculator.new
puts calc.compute(  10, 3,:add)
puts calc.compute( 10,3,  :sub )
