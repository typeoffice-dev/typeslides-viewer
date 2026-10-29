// A display that exists only while this process runs, for the scenarios that need a second
// display (the slide show beside the presenter view): `virtual-display <width> <height>` adds a
// display of that many points at scale 1 through CoreGraphics' virtual display classes, prints
// its display ID once the system lists it, and removes it when the process ends (stdin closes,
// SIGTERM or SIGINT). The classes are CoreGraphics' own (the ones screen sharing and display
// extension apps use) and are declared here as the system's frameworks export them.
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#include <signal.h>

@interface CGVirtualDisplayDescriptor : NSObject
@property(retain, nonatomic) dispatch_queue_t queue;
@property(retain, nonatomic) NSString *name;
@property(nonatomic) unsigned int maxPixelsHigh;
@property(nonatomic) unsigned int maxPixelsWide;
@property(nonatomic) CGSize sizeInMillimeters;
@property(nonatomic) unsigned int productID;
@property(nonatomic) unsigned int vendorID;
@property(nonatomic) unsigned int serialNum;
@end

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned int)width height:(unsigned int)height refreshRate:(double)refreshRate;
@end

@interface CGVirtualDisplaySettings : NSObject
@property(retain, nonatomic) NSArray *modes;
@property(nonatomic) unsigned int hiDPI;
@end

@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@property(readonly, nonatomic) unsigned int displayID;
@end

static volatile sig_atomic_t done = 0;

static void stop(int signal) {
  (void)signal;
  done = 1;
}

/// Whether the system lists the display `id` among the active ones.
static BOOL listed(CGDirectDisplayID id) {
  CGDirectDisplayID ids[32];
  uint32_t count = 0;
  if (CGGetActiveDisplayList(32, ids, &count) != kCGErrorSuccess) return NO;
  for (uint32_t i = 0; i < count; i++) {
    if (ids[i] == id) return YES;
  }
  return NO;
}

int main(int argc, char **argv) {
  @autoreleasepool {
    if (argc < 3) {
      fprintf(stderr, "usage: virtual-display <width> <height>\n");
      return 64;
    }
    unsigned int width = (unsigned int)atoi(argv[1]);
    unsigned int height = (unsigned int)atoi(argv[2]);
    signal(SIGTERM, stop);
    signal(SIGINT, stop);
    CGVirtualDisplayDescriptor *descriptor = [[CGVirtualDisplayDescriptor alloc] init];
    descriptor.queue = dispatch_get_main_queue();
    descriptor.name = @"SlideGlance E2E";
    descriptor.maxPixelsWide = width;
    descriptor.maxPixelsHigh = height;
    // A 96 dpi panel: 0.2646 mm a pixel.
    descriptor.sizeInMillimeters = CGSizeMake(width * 0.2646, height * 0.2646);
    descriptor.productID = 0x5347;
    descriptor.vendorID = 0x5347;
    // A serial of its own each run: the system keeps a removed display's serial a while.
    descriptor.serialNum = (unsigned int)getpid();
    CGVirtualDisplay *display = [[CGVirtualDisplay alloc] initWithDescriptor:descriptor];
    if (display == nil) {
      fprintf(stderr, "the system made no virtual display\n");
      return 2;
    }
    CGVirtualDisplaySettings *settings = [[CGVirtualDisplaySettings alloc] init];
    settings.hiDPI = 0;
    settings.modes = @[ [[CGVirtualDisplayMode alloc] initWithWidth:width height:height refreshRate:60] ];
    if (![display applySettings:settings]) {
      fprintf(stderr, "the virtual display refused its mode\n");
      return 3;
    }
    NSDate *limit = [NSDate dateWithTimeIntervalSinceNow:10];
    while (!listed(display.displayID) && [limit timeIntervalSinceNow] > 0) {
      [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.05]];
    }
    if (!listed(display.displayID)) {
      fprintf(stderr, "the system never listed the virtual display\n");
      return 4;
    }
    printf("%u\n", display.displayID);
    fflush(stdout);
    // Ends with the lane: a closed stdin or a signal.
    dispatch_source_t input = dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, 0, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(input, ^{
      char buffer[64];
      if (read(0, buffer, sizeof buffer) <= 0) done = 1;
    });
    dispatch_resume(input);
    while (!done) {
      [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.1]];
    }
  }
  return 0;
}
