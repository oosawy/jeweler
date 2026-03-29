# Top-level comment
# Another top-level comment

class Calculator  <  Base
  # Addition method
  def add( a,b )
      a+b
  end

  # Subtraction method
  # with two params
  def subtract(a,    b)
        a -   b
  end

  def compute( x,y, op )
      if op==:add
            # Add case
            result = add( x,y )
      elsif op == :sub
        result=subtract(x ,  y)
      else
              # Default case
              result = nil
      end
      result
  end

  # TODO: implement division
end

# Entry point
calc=Calculator.new
puts calc.compute(  10, 3,:add)
