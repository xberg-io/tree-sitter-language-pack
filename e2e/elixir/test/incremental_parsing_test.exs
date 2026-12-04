defmodule E2e.IncrementalParsingTest do
  use ExUnit.Case, async: true

  alias TreeSitterLanguagePack, as: Tslp
  alias TreeSitterLanguagePack.{InputEdit, Pack, Parser, Point, Tree}

  test "reuses edited trees through both public parser interfaces" do
    {:ok, pack} = Tslp.pack_with_config()
    {:ok, parser} = Pack.parser(pack, "python")
    original = Parser.parse(parser, "x = 'é'\n")

    {:ok, edited} =
      Tree.edited(original, %InputEdit{
        start_byte: 5,
        old_end_byte: 7,
        new_end_byte: 9,
        start_position: %Point{row: 0, column: 5},
        old_end_position: %Point{row: 0, column: 7},
        new_end_position: %Point{row: 0, column: 9}
      })

    source = "x = '🙂'\n"
    expected = parser |> Tslp.parser_parse(source) |> sexp()
    assert parser |> Parser.parse_incremental(source, edited) |> sexp() == expected
    assert parser |> Tslp.parser_parse_incremental(source, edited) |> sexp() == expected
  end

  defp sexp(tree), do: tree |> Tslp.tree_root_node() |> Tslp.node_to_sexp()
end
