// queueing sample
package samples.queue;

channelinterface ILink
{
}

channel FastLink extends ned.DatarateChannel like ILink
{
    datarate = 10Gbps;
}

moduleinterface ISink
{
    gates:
        input in;
}

simple Source
{
    parameters:
        int capacity = default(10);
        @display("i=block/source");
    gates:
        output out;
}

simple Sink like ISink
{
    gates:
        input in;
}

module Node
{
}

network QueueNet
{
    submodules:
        source: Source;
        sink: <default("Sink")> like ISink;
    connections:
        source.out --> sink.in;
}
