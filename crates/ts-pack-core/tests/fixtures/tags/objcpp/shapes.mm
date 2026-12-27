@import Foundation;

struct Point {
  int x;
  int y;
};

union Number {
  int whole;
  float fraction;
} scratch;

enum Color { Red, Green };

typedef unsigned int Index;

class Counter {
 public:
  int next();
};

int Counter::next() {
  return 1;
}

static int clamp(int value) {
  return value;
}

@protocol Drawable
- (void)draw;
@end

@interface Shape : NSObject
@property int sides;
@property (nonatomic, strong) NSString *label;
- (int)area;
@end

@implementation Square : Shape
- (int)perimeter {
  return [Calculator measure];
}
@end
