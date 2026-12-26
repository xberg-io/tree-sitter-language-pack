namespace my.bookshop;

context catalog {
  type Amount : Decimal;
  aspect managed { createdAt : Timestamp; }
  entity Books { key ID : Integer; }
  view Cheap as select from Books;
  event Ordered { book : Integer; }
}

service CatalogService {
  action order(book : Integer);
  function total() returns Integer;
}
