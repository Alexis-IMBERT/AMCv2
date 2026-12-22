# Met à niveau les bases d'un dossier `data` avec le code d'AMC.
use strict;
use warnings;
use AMC::Basic;
use AMC::Data;

use_gettext();

my $data = AMC::Data->new( $ARGV[0], on_error => 'stderr,die' );
$data->module($_) for qw(layout capture scoring association report);
$data->disconnect;
