import "pe"

private rule Suspicious_Packer : packer executable
{
    meta:
        author = "detection-team"
        description = "detects a packed executable"
        version = 2
        active = true
    strings:
        $magic = { 4D 5A 90 00 }
        $text = "UPX" ascii wide nocase
        $regex = /evil[0-9]+/
    condition:
        $magic and $text and filesize < 10MB
}

rule Helper
{
    strings:
        $a = "abc"
        $b = "def"
    condition:
        $a and any of them
}

rule Main
{
    condition:
        Suspicious_Packer and Helper
}
