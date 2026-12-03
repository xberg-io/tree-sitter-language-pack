module counter {
  type Count = int
  const MAX: Count
  var count: Count

  pure def inc(i: Count): Count = i + 1

  action init = all {
    count' = 0,
  }
}
