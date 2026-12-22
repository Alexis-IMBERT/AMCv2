# Lit un fichier d'options comme AMC::Config::pref_xml_lit, et l'écrit en JSON.
use strict;
use warnings;
use JSON::PP;
use XML::Simple;

my $options = XMLin(
    $ARGV[0],
    SuppressEmpty => '',
    ForceArray    => [qw(docs email_attachment printer recent_projects)],
);
print JSON::PP->new->utf8->canonical->pretty->encode($options);
