#!/usr/bin/perl
# Translates AMC-TXT sources to LaTeX with AMC.
#
#     text.pl SOURCE.txt…
#
# Writes SOURCE.tex next to each source. AMC must be installed.

use strict;
use warnings;
use AMC::Filter::plain;

{
    no warnings 'redefine';

    # Fonts may be missing here.
    *AMC::Filter::plain::check = sub { };
}

for my $source (@ARGV) {
    ( my $output = $source ) =~ s/\.txt$/.tex/;
    my $filter = AMC::Filter::plain->new();
    $filter->filter( $source, $output );
    die "$source: " . join( ', ', $filter->errors ) . "\n" if $filter->errors;

    # AMC writes some packages in random order.
    open( my $in, '<', $output ) or die $!;
    my $text = join '', <$in>;
    close $in;
    $text =~ s/((?:\\usepackage\{(?:csvsimple|fancyvrb|needspace|pdfpages)\}\n)+)/join '', sort split m{^}, $1/me;
    open( my $out, '>', $output ) or die $!;
    print $out $text;
    close $out;
}
