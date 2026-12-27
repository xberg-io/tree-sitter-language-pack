include { FASTQC } from './modules/fastqc'

params {
    input: Path
}

params.outdir = 'results'

record Sample {
    id: String
}

enum Strand {
    FORWARD,
    REVERSE
}

def helper(x) {
    return x
}

process ALIGN {
    input:
    val x

    output:
    stdout

    script:
    "echo hello"
}

agent SUMMARIZE {
    input:
    text: String

    output:
    summary: String

    prompt:
    "Summarize: ${text}"
}

workflow PIPELINE {
    main:
    reads = channel.fromPath(params.input)
    println "starting"
    log.info "running"
    ALIGN(helper(reads))
    result = FASTQC.out
}
