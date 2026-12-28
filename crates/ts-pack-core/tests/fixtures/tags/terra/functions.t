local function func_one() end
func_one()

local func_two = function() end

local tbl = {
  func_in_table = function() end,
}

function tbl.func_dot() end

function tbl:func_colon() end

tbl:func_colon()

tbl.func_assigned = function() end
